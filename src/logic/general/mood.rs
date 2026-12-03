//! チャンネルのムード分析の純ロジック部分。
//! 元: core/general/mood/cog.py
//!
//! 履歴取得（Discord）と Groq API 呼び出しは対象外。ここでは対象発言の
//! 抽出条件・プロンプト組み立て・応答の分割（2000字）のみを移植する。

/// 使用モデル（Python 版 `self.model`）。
pub const MODEL: &str = "llama-3.3-70b-versatile";
/// 分析対象の期間（過去21日 = 3週間）。
pub const HISTORY_DAYS: u32 = 21;
/// 履歴取得の上限件数。
pub const HISTORY_LIMIT: usize = 1000;
/// 送信時の分割サイズ（Discord の2000字制限、Python 版のスライス幅）。
pub const CHUNK_LEN: usize = 2000;

/// 分析開始時の文面。
pub const START_MESSAGE: &str =
    "分析を開始します。メッセージ履歴の取得に時間がかかる場合があります。";
/// 対象が無い場合の文面。
pub const NO_MESSAGES_MESSAGE: &str = "分析対象のメッセージが見つかりませんでした。";
/// エラー時の文面。
pub const ERROR_MESSAGE: &str = "エラーが発生しました。時間をおいて再試行してください。";

/// 分析対象の発言を抽出する（Python 版の履歴走査フィルタ）。
/// 条件: Bot でない・本文が空でない・コマンド接頭辞で始まらない。
/// 入力は新しい順でも古い順でも、与えられた順序を保つ。
pub fn collect_targets<'a>(
    messages: impl IntoIterator<Item = (bool, &'a str)>,
    prefix: &str,
) -> Vec<String> {
    messages
        .into_iter()
        .filter(|(is_bot, content)| !is_bot && !content.is_empty() && !content.starts_with(prefix))
        .map(|(_, content)| content.to_string())
        .collect()
}

/// 分析プロンプトを組み立てる（Python 版の文面どおり）。
/// 発言は "\n" で連結する（Python 版 `"\n".join(messages_text)`）。
pub fn build_prompt(messages: &[String]) -> String {
    let combined = messages.join("\n");
    format!(
        "以下のテキストは、あるチャネルの過去3週間のチャット発言履歴です。\n\
         これらの発言から、チャンネル全体の雰囲気（ムード）、主な話題、活気などを分析し、要約してください。\n\n\
         発言履歴:\n{combined}"
    )
}

/// 分析結果を送信単位に分割する（Python 版の2000字スライス）。
/// 字数はコードポイント単位。2000字以下なら分割しない。
pub fn chunk_response(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= CHUNK_LEN {
        return vec![text.to_string()];
    }
    chars
        .chunks(CHUNK_LEN)
        .map(|c| c.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_python() {
        assert_eq!(MODEL, "llama-3.3-70b-versatile");
        assert_eq!(HISTORY_DAYS, 21);
        assert_eq!(HISTORY_LIMIT, 1000);
        assert_eq!(CHUNK_LEN, 2000);
    }

    #[test]
    fn collect_targets_filters() {
        let messages = vec![
            (false, "こんにちは"),
            (true, "botの発言"),
            (false, ""),
            (false, "!command 引数"),
            (false, "普通の発言"),
        ];
        let got = collect_targets(messages, "!");
        assert_eq!(
            got,
            vec!["こんにちは".to_string(), "普通の発言".to_string()]
        );
    }

    #[test]
    fn collect_targets_empty() {
        let messages: Vec<(bool, &str)> = vec![(true, "x"), (false, "")];
        assert!(collect_targets(messages, "!").is_empty());
    }

    #[test]
    fn build_prompt_text() {
        let messages = vec!["一言目".to_string(), "二言目".to_string()];
        assert_eq!(
            build_prompt(&messages),
            "以下のテキストは、あるチャネルの過去3週間のチャット発言履歴です。\n\
             これらの発言から、チャンネル全体の雰囲気（ムード）、主な話題、活気などを分析し、要約してください。\n\n\
             発言履歴:\n一言目\n二言目"
        );
    }

    #[test]
    fn chunk_response_short_is_single() {
        assert_eq!(chunk_response("短い"), vec!["短い".to_string()]);
        let exact = "あ".repeat(2000);
        assert_eq!(chunk_response(&exact), vec![exact]);
    }

    #[test]
    fn chunk_response_splits_by_codepoints() {
        let text = "あ".repeat(4500);
        let chunks = chunk_response(&text);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].chars().count(), 2000);
        assert_eq!(chunks[1].chars().count(), 2000);
        assert_eq!(chunks[2].chars().count(), 500);
        assert_eq!(chunks.concat(), text);
    }
}
