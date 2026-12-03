//! 判定（Needle 分類）の純ロジック部分。
//! 元: core/general/judgement/cog.py
//!
//! Needle エンジン本体（外部ライブラリ）と Discord 配線・発言ログ収集は
//! 対象外。ここでは分類レベル定義・判定項目バンク・スコア集計・
//! ステータスラベル・グラデーション色・メッセージ整形のみを移植する。
//!
//! 分類は float スコアではなく enum（閉じた選択肢）で行うのが Python 版の
//! 仕様: 数値は発言ログに根拠が無いため grounding で埋まらず、enum なら
//! 文法で出力が固定され根拠スパンがなくても選べる。

/// 分類レベル（閉じた選択肢、Python 版 `LEVELS` と同順）。
pub const LEVELS: [&str; 5] = ["very_low", "low", "medium", "high", "very_high"];

/// レベル → 0-100 スコア（Python 版 `LEVEL_SCORES`）。
pub fn level_score(level: &str) -> Option<f64> {
    match level {
        "very_low" => Some(0.0),
        "low" => Some(25.0),
        "medium" => Some(50.0),
        "high" => Some(75.0),
        "very_high" => Some(100.0),
        _ => None,
    }
}

/// 判定項目1件（Python 版 `JUDGE_TYPES` の値）。
/// `low` / `high` は very_low / very_high が何を意味するかの説明文。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JudgeType {
    pub key: &'static str,
    pub name: &'static str,
    pub low: &'static str,
    pub high: &'static str,
}

/// 判定項目バンク（Python 版 `JUDGE_TYPES` と同順）。
pub const JUDGE_TYPES: [JudgeType; 7] = [
    JudgeType {
        key: "safety",
        name: "安全度",
        low: "dangerous, threatening or reckless",
        high: "safe, harmless and friendly",
    },
    JudgeType {
        key: "hentai",
        name: "変態度",
        low: "normal, nothing sexual",
        high: "highly perverted, sexual",
    },
    JudgeType {
        key: "intelligent",
        name: "知性度",
        low: "unintelligent, careless",
        high: "highly intelligent, thoughtful",
    },
    JudgeType {
        key: "kichigai",
        name: "キチガイ度",
        low: "normal and sane",
        high: "insane, bizarre, incoherent",
    },
    JudgeType {
        key: "hage",
        name: "ハゲ度",
        low: "no relation to hair loss or baldness",
        high: "about baldness or hair loss",
    },
    JudgeType {
        key: "bot",
        name: "ボット度",
        low: "human-like, natural",
        high: "bot-like, repetitive, templated",
    },
    JudgeType {
        key: "kire",
        name: "キレ度",
        low: "calm",
        high: "extremely angry",
    },
];

/// キーから判定項目を引く。
pub fn judge_type(key: &str) -> Option<&'static JudgeType> {
    JUDGE_TYPES.iter().find(|t| t.key == key)
}

/// Needle ツール（分類スキーマ）の名前（Python 版 `create_model("rate_message", ...)`）。
pub const RATING_TOOL_NAME: &str = "rate_message";

/// 分類スキーマの doc 文字列（Python 版 `_build_rating_model` の `__doc__`）。
pub fn rating_tool_doc(info: &JudgeType) -> String {
    format!("Rate the {} level of one chat message.", info.name)
}

/// 分類スキーマの level フィールド説明（Python 版 `Field(description=...)`）。
pub fn rating_level_description(info: &JudgeType) -> String {
    format!(
        "{} level: very_low = {}, very_high = {}",
        info.name, info.low, info.high
    )
}

/// 発言ログ収集の上限（サーバー全体で最大500件、Python 版のコメント・実装値）。
pub const MAX_MESSAGES: usize = 500;
/// 1チャンネルあたりの履歴取得件数。
pub const HISTORY_PER_CHANNEL: usize = 100;
/// 判定に使うサンプル件数の上限。
pub const SAMPLE_LIMIT: usize = 30;

/// 収集した発言数に対して実際に判定する件数（`min(len, 30)`）。
pub fn sample_count(total: usize) -> usize {
    total.min(SAMPLE_LIMIT)
}

/// 発言本文の整形（改行→空白、100字まで）。Python 版の
/// `content.replace("\n", " ")[:100]` に対応（字数はコードポイント単位）。
pub fn clean_message(content: &str) -> String {
    content.replace('\n', " ").chars().take(100).collect()
}

/// スコアの平均（0-100）。空なら None（Python 版は呼び出し側で空を除外する）。
pub fn average_score(scores: &[f64]) -> Option<f64> {
    if scores.is_empty() {
        return None;
    }
    Some(scores.iter().sum::<f64>() / scores.len() as f64)
}

/// スコアに応じた固定ラベル（Python 版 `_get_status_label`）。
pub fn status_label(score: f64) -> &'static str {
    if score >= 80.0 {
        "極めて高い傾向が検出されました。"
    } else if score >= 60.0 {
        "やや高い傾向が見られます。"
    } else if score >= 40.0 {
        "標準的な範囲内です。"
    } else if score >= 20.0 {
        "傾向は控えめです。"
    } else {
        "該当する傾向はほぼ見られません。"
    }
}

/// スコアに応じたグラデーション色 (R, G, B)。
/// 0 で赤 (255,0,0)、50 で黄 (255,255,0)、100 で緑 (0,255,0)。
/// Python 版 `_calculate_gradient_color` の int() 切り捨てまで再現する。
pub fn gradient_color(score: f64) -> (u8, u8, u8) {
    let normalized = (score / 100.0).clamp(0.0, 1.0);
    if normalized < 0.5 {
        let factor = normalized * 2.0;
        (255, (255.0 * factor) as u8, 0)
    } else {
        let factor = (normalized - 0.5) * 2.0;
        ((255.0 * (1.0 - factor)) as u8, 255, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_scores() {
        assert_eq!(LEVELS, ["very_low", "low", "medium", "high", "very_high"]);
        assert_eq!(level_score("very_low"), Some(0.0));
        assert_eq!(level_score("low"), Some(25.0));
        assert_eq!(level_score("medium"), Some(50.0));
        assert_eq!(level_score("high"), Some(75.0));
        assert_eq!(level_score("very_high"), Some(100.0));
        assert_eq!(level_score("unknown"), None);
    }

    #[test]
    fn judge_types_bank() {
        assert_eq!(JUDGE_TYPES.len(), 7);
        let keys: Vec<&str> = JUDGE_TYPES.iter().map(|t| t.key).collect();
        assert_eq!(
            keys,
            [
                "safety",
                "hentai",
                "intelligent",
                "kichigai",
                "hage",
                "bot",
                "kire"
            ]
        );
        let safety = judge_type("safety").unwrap();
        assert_eq!(safety.name, "安全度");
        assert_eq!(safety.low, "dangerous, threatening or reckless");
        assert_eq!(safety.high, "safe, harmless and friendly");
        assert!(judge_type("nope").is_none());
    }

    #[test]
    fn rating_schema_texts() {
        let info = judge_type("hage").unwrap();
        assert_eq!(RATING_TOOL_NAME, "rate_message");
        assert_eq!(
            rating_tool_doc(info),
            "Rate the ハゲ度 level of one chat message."
        );
        assert_eq!(
            rating_level_description(info),
            "ハゲ度 level: very_low = no relation to hair loss or baldness, \
             very_high = about baldness or hair loss"
        );
    }

    #[test]
    fn clean_message_rules() {
        assert_eq!(clean_message("a\nb\nc"), "a b c");
        let long = "あ".repeat(150);
        assert_eq!(clean_message(&long).chars().count(), 100);
        assert_eq!(clean_message(""), "");
    }

    #[test]
    fn sample_count_caps_at_30() {
        assert_eq!(sample_count(0), 0);
        assert_eq!(sample_count(12), 12);
        assert_eq!(sample_count(30), 30);
        assert_eq!(sample_count(500), 30);
    }

    #[test]
    fn average_score_basics() {
        assert_eq!(average_score(&[]), None);
        assert_eq!(average_score(&[100.0]), Some(100.0));
        assert_eq!(average_score(&[0.0, 25.0, 100.0]), Some(125.0 / 3.0));
    }

    #[test]
    fn status_label_thresholds() {
        assert_eq!(status_label(100.0), "極めて高い傾向が検出されました。");
        assert_eq!(status_label(80.0), "極めて高い傾向が検出されました。");
        assert_eq!(status_label(79.9), "やや高い傾向が見られます。");
        assert_eq!(status_label(60.0), "やや高い傾向が見られます。");
        assert_eq!(status_label(40.0), "標準的な範囲内です。");
        assert_eq!(status_label(20.0), "傾向は控えめです。");
        assert_eq!(status_label(19.9), "該当する傾向はほぼ見られません。");
        assert_eq!(status_label(0.0), "該当する傾向はほぼ見られません。");
    }

    #[test]
    fn gradient_color_key_points() {
        assert_eq!(gradient_color(0.0), (255, 0, 0));
        assert_eq!(gradient_color(50.0), (255, 255, 0));
        assert_eq!(gradient_color(100.0), (0, 255, 0));
        // 25: factor=0.5 → G = int(255*0.5) = 127（切り捨て）
        assert_eq!(gradient_color(25.0), (255, 127, 0));
        // 75: factor=0.5 → R = int(255*0.5) = 127
        assert_eq!(gradient_color(75.0), (127, 255, 0));
        // 範囲外はクランプ
        assert_eq!(gradient_color(-10.0), (255, 0, 0));
        assert_eq!(gradient_color(250.0), (0, 255, 0));
    }
}
