//! リプライ＋メンションで文章を評価する JudgeComment の判定部。
//! 元: core/general/judge_comment/cog.py
//!
//! メッセージ取得・HTTP 送信は対象外。評価軸の定義、軸の選択、
//! リクエストペイロードの構築、スコア換算と文面だけを移植する。
//! エンドポイントの正は game/hub の autoplay 側（DEFAULT_D1_ENDPOINT）。

/// 評価軸1件の定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JudgeOption {
    pub name: &'static str,
    pub instructions: &'static str,
    /// スコア 1〜5 に対応する基準文（5件）。
    pub criteria: [&'static str; 5],
}

/// 評価軸の定義（原本 options、定義順も原本どおり）。
pub const OPTIONS: [JudgeOption; 4] = [
    JudgeOption {
        name: "難解",
        instructions: "How esoteric, complex, or difficult to comprehend is this text?",
        criteria: [
            "Extremely simple and direct",
            "Common and clear",
            "Slightly complex or technical",
            "Hard to understand or abstract",
            "Extremely complex, esoteric, or incomprehensible",
        ],
    },
    JudgeOption {
        name: "知能",
        instructions: "How intelligent, logical, and insightful is this text?",
        criteria: [
            "No logic, highly uneducated or nonsensical",
            "Basic and mundane statement",
            "Logical and well-structured",
            "Highly intelligent and analytical",
            "Genius-level, profoundly insightful and academic",
        ],
    },
    JudgeOption {
        name: "キチガイ",
        instructions: "How crazy, unhinged, absurd, or bizarre is this text?",
        criteria: [
            "Completely normal and sane",
            "Slightly odd or unusual",
            "Noticeably bizarre or eccentric",
            "Highly unhinged and chaotic",
            "Extremely crazy, insane, or completely absurd",
        ],
    },
    JudgeOption {
        name: "大喜利",
        instructions: "How funny, witty, clever, or comedy-focused is this response?",
        criteria: [
            "Not funny at all, completely serious or boring",
            "Slightly amusing",
            "Moderately funny or clever response",
            "Very funny, witty, and clever Ogiri answer",
            "Masterpiece of humor, extremely funny and genius wit",
        ],
    },
];

/// メッセージ本文に含まれる最初の評価軸を選ぶ（Python 版 on_message
/// の判定部）。定義順に走査し、最初に含まれた軸が勝つ。
pub fn select_option(content: &str) -> Option<&'static JudgeOption> {
    OPTIONS.iter().find(|option| content.contains(option.name))
}

/// JSON 文字列のエスケープ（ペイロード構築用）。
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

/// d1-omni へ送るリクエストペイロードの JSON（Python 版 payload）。
pub fn build_payload(target_text: &str, option: &JudgeOption) -> String {
    let criteria = option
        .criteria
        .iter()
        .map(|c| format!("\"{}\"", json_escape(c)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
"{{\"state\": \"{}\", \"questions\": {{\"eval\": {{\"type\": \"score\", \"instructions\": \"{}\", \"criteria\": [{}]}}}}}}",
json_escape(target_text),
json_escape(option.instructions),
criteria
)
}

/// Python の round()（banker's rounding:.5 は偶数側へ丸める）。
fn py_round(x: f64) -> i64 {
    if !x.is_finite() {
        return 0;
    }
    let floor = x.floor();
    let diff = x - floor;
    let rounded = if diff < 0.5 {
        floor
    } else if diff > 0.5 {
        floor + 1.0
    } else if (floor as i64).rem_euclid(2) == 0 {
        floor
    } else {
        floor + 1.0
    };
    rounded as i64
}

/// score（1.0〜5.0）を 0〜100 点に換算する（Python 版の
/// round((score - 1) / (5 - 1) * 100)）。
pub fn score_to_points(score: f64) -> i64 {
    py_round((score - 1.0) / 4.0 * 100.0)
}

/// 評価結果の文面。
pub fn result_message(option_name: &str, points: i64) -> String {
    format!("【{}評価】 **{}** / 100点", option_name, points)
}

/// 評価対象にテキストが無い場合の文面。
pub const NO_TEXT_MESSAGE: &str = "評価対象のメッセージにテキストが存在しません。";
/// 評価サーバーのエラー文面。
pub const SERVER_ERROR_MESSAGE: &str =
    "評価サーバーエラーが発生しました。時間をおいて再試行してください。";
/// 通信エラーの文面。
pub const COMMS_ERROR_MESSAGE: &str = "通信エラーが発生しました。時間をおいて再試行してください。";

/// 応答の解釈（Python 版 on_message の応答部）。
/// HTTP 200 以外はサーバーエラー。score が無ければ既定 1.0。
pub fn interpret_response(status: u16, score: Option<f64>) -> Result<i64, &'static str> {
    if status != 200 {
        return Err(SERVER_ERROR_MESSAGE);
    }
    Ok(score_to_points(score.unwrap_or(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_table() {
        let names: Vec<&str> = OPTIONS.iter().map(|o| o.name).collect();
        assert_eq!(names, vec!["難解", "知能", "キチガイ", "大喜利"]);
        for option in OPTIONS {
            assert_eq!(option.criteria.len(), 5);
        }
        assert_eq!(
            OPTIONS[0].instructions,
            "How esoteric, complex, or difficult to comprehend is this text?"
        );
        assert_eq!(
            OPTIONS[3].criteria[4],
            "Masterpiece of humor, extremely funny and genius wit"
        );
    }

    #[test]
    fn select_option_first_in_definition_order() {
        // 定義順（難解→知能→キチガイ→大喜利）に最初に含まれた軸が勝つ。
        assert_eq!(
            select_option("この文の知能を測って").map(|o| o.name),
            Some("知能")
        );
        assert_eq!(
            select_option("キチガイかつ難解").map(|o| o.name),
            Some("難解")
        );
        assert_eq!(select_option("関係ない文"), None);
    }

    #[test]
    fn score_conversion_matches_python() {
        // オラクル（原本の換算式を実行）: round((s-1)/4*100)、銀行丸め。
        let cases = [
            (1.0, 0),
            (5.0, 100),
            (3.0, 50),
            (2.5, 38),
            (4.5, 88),
            (1.5, 12),
            (3.25, 56),
        ];
        for (score, expected) in cases {
            assert_eq!(score_to_points(score), expected, "score={score}");
        }
    }

    #[test]
    fn payload_shape() {
        let option = &OPTIONS[0];
        let payload = build_payload("テスト\"文", option);
        assert!(payload.contains("\"state\": \"テスト\\\"文\""));
        assert!(payload.contains("\"type\": \"score\""));
        assert!(payload.contains(
            "\"instructions\": \"How esoteric, complex, or difficult to comprehend is this text?\""
        ));
        assert!(payload.contains("\"Extremely simple and direct\""));
        assert!(payload.contains("\"Extremely complex, esoteric, or incomprehensible\""));
    }

    #[test]
    fn interpret_response_branches() {
        assert_eq!(interpret_response(200, Some(5.0)), Ok(100));
        assert_eq!(interpret_response(200, None), Ok(0)); // score 既定 1.0 → 0点
        assert_eq!(
            interpret_response(500, Some(5.0)),
            Err(SERVER_ERROR_MESSAGE)
        );
        assert_eq!(result_message("難解", 88), "【難解評価】 **88** / 100点");
        assert_eq!(
            NO_TEXT_MESSAGE,
            "評価対象のメッセージにテキストが存在しません。"
        );
        assert_eq!(
            COMMS_ERROR_MESSAGE,
            "通信エラーが発生しました。時間をおいて再試行してください。"
        );
    }
}
