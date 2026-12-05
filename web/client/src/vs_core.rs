//! viewslopper の純粋ロジック（原本: web/lib/viewslopper/viewslopper.ts の
//! 判決文、viewslopper-card.ts のファイル名、viewslopper-history.ts）。
//! 判決文はサーバー側 weblib/viewslopper.rs と同じ文面（結果表示は
//! クライアント側で組み立てるためこちらにも持つ）。

use serde_json::{json, Value};

/// スコア帯の色（原本 ResultView の scoreColor / card の cardScoreColor）。
pub fn score_color(score: i64) -> &'static str {
    if score < 20 {
        "#46a758"
    } else if score < 40 {
        "#8ece5a"
    } else if score < 60 {
        "#e5b83b"
    } else if score < 80 {
        "#e57c3b"
    } else {
        "#e5484d"
    }
}

/// スコア帯ごとの一言判決（原本 verdictFor）。
pub fn verdict_for(score: i64) -> &'static str {
    if score < 10 {
        "奇跡。人間が書いた形跡がある。"
    } else if score < 20 {
        "ほぼ人間。だが油断するとすぐAIに寄るぞ。"
    } else if score < 40 {
        "うっすらAI臭。誤魔化せてると思うな。"
    } else if score < 60 {
        "中身スカスカまであと一歩。言い逃れは効かない。"
    } else if score < 80 {
        "はい、Slopです。言い訳は受け付けない。"
    } else {
        "Slopの化身。人間、辞めたんか？"
    }
}

/// UX摩擦の一言判決（原本 uxVerdictFor）。
pub fn ux_verdict_for(friction: i64) -> &'static str {
    if friction < 20 {
        "摩擦なし。今日だけは褒めてやる。"
    } else if friction < 40 {
        "まあ我慢できる。次は迷わせるな。"
    } else if friction < 60 {
        "迷子製造機。来た人を帰す気か？"
    } else if friction < 80 {
        "摩擦まみれ。触るたびに人を消耗させるな。"
    } else {
        "開いた時点で敗北宣言。作り直せ。"
    }
}

/// 外観スコアの一言判決（原本 appearanceVerdictFor）。
pub fn appearance_verdict_for(score: i64) -> &'static str {
    if score < 20 {
        "見た目はまとも。今日はここだけ褒める。"
    } else if score < 40 {
        "量産顔に寄り始めてる。個性、どこ置いた？"
    } else if score < 60 {
        "テンプレの匂いがする。既視感の塊だ。"
    } else if score < 80 {
        "AI生成丸出しの顔。名前を隠せば判別不能。"
    } else {
        "見た目が完全に量産品。人間味ゼロ。"
    }
}

/// カード用の一言判決（短縮版、原本 cardVerdict）。
pub fn card_verdict(score: i64) -> &'static str {
    if score < 10 {
        "奇跡。人間が書いた形跡あり"
    } else if score < 20 {
        "ほぼ人間。油断するとAIに寄る"
    } else if score < 40 {
        "うっすらAI臭。誤魔化せてない"
    } else if score < 60 {
        "中身スカスカ寸前。言い逃れ不可"
    } else if score < 80 {
        "はい、Slopです"
    } else {
        "Slopの化身。人間、辞めたんか？"
    }
}

/// 保存ファイル名: viewslopper-<host>-<score>.png（原本 buildCardFileName）。
/// host は URL のホスト名（英数・ドット・ハイフン以外は - に置換）。
pub fn build_card_file_name(host: Option<&str>, score: i64) -> String {
    let sanitized = match host {
        Some(h) => {
            let mut out = String::new();
            let mut in_invalid = false;
            for c in h.chars() {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    out.push(c);
                    in_invalid = false;
                } else if !in_invalid {
                    out.push('-');
                    in_invalid = true;
                }
            }
            out.trim_matches('-').to_string()
        }
        None => String::new(),
    };
    let host = if sanitized.is_empty() {
        "result"
    } else {
        &sanitized
    };
    format!("viewslopper-{host}-{score}.png")
}

/// 文字数ベースの省略（原本 ellipsize。カード描画側は fit_text が同じ規則を内包）。
#[allow(dead_code)]
pub fn ellipsize(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    format!("{}…", chars[..keep].iter().collect::<String>())
}

// ------------------------------------------------------------
// 履歴（viewslopper-history.ts）
// ------------------------------------------------------------

pub const HISTORY_KEY: &str = "viewslopper.history.v1";
pub const HISTORY_LIMIT: usize = 50;

/// API応答から履歴エントリを作る（原本 toHistoryEntry）。形が壊れていたら None。
pub fn to_history_entry(result: &Value, saved_at: f64) -> Option<Value> {
    if !result.is_object() {
        return None;
    }
    let url = result.get("url")?.as_str()?;
    let score = result.get("score")?.clone();
    if !score.is_number() {
        return None;
    }
    // 数値は原本の JSON 表現のまま保持する（30 を 30.0 にしない）。
    let number_or_null = |v: Option<&Value>| match v {
        Some(n) if n.is_number() => n.clone(),
        _ => Value::Null,
    };
    let ux_friction = number_or_null(result.get("ux").and_then(|ux| ux.get("friction")));
    let appearance_score = number_or_null(result.get("appearance").and_then(|a| a.get("score")));
    let saved_at_json = if saved_at.fract() == 0.0 && saved_at.abs() < 9.0e15 {
        json!(saved_at as i64)
    } else {
        json!(saved_at)
    };
    Some(json!({
        "savedAt": saved_at_json,
        "url": url,
        "title": result.get("title").and_then(|v| v.as_str()).unwrap_or(""),
        "score": score,
        "grade": result.get("grade").and_then(|v| v.as_str()).unwrap_or(""),
        "uxFriction": ux_friction,
        "appearanceScore": appearance_score,
        "result": result,
    }))
}

/// 履歴エントリの形検証（原本 isValidEntry）。
pub fn is_valid_entry(value: &Value) -> bool {
    value.is_object()
        && value.get("savedAt").map(|v| v.is_number()).unwrap_or(false)
        && value.get("url").map(|v| v.is_string()).unwrap_or(false)
        && value.get("score").map(|v| v.is_number()).unwrap_or(false)
        && value.get("result").is_some()
}

/// 保存済み JSON 文字列から履歴を読む（原本 loadHistory の解析部分）。
pub fn parse_history(raw: Option<&str>) -> Vec<Value> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(arr) = parsed.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter(|e| is_valid_entry(e))
        .take(HISTORY_LIMIT)
        .cloned()
        .collect()
}

/// 履歴に1件足す（同一 URL は最新だけ残し先頭へ、上限超過は古い順に捨てる）。
/// 原本 saveHistory の配列変換部分。
pub fn history_after_save(current: &[Value], entry: Option<Value>) -> Vec<Value> {
    let Some(entry) = entry else {
        return current.to_vec();
    };
    let url = entry
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut next = vec![entry];
    for e in current {
        if e.get("url").and_then(|v| v.as_str()) != Some(url.as_str()) {
            next.push(e.clone());
        }
    }
    next.truncate(HISTORY_LIMIT);
    next
}

/// 1件削除した履歴（原本 removeHistoryEntry の配列変換部分）。
pub fn history_after_remove(current: &[Value], saved_at: f64) -> Vec<Value> {
    current
        .iter()
        .filter(|e| e.get("savedAt").and_then(|v| v.as_f64()) != Some(saved_at))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_bands() {
        assert_eq!(verdict_for(5), "奇跡。人間が書いた形跡がある。");
        assert_eq!(verdict_for(85), "Slopの化身。人間、辞めたんか？");
        assert_eq!(ux_verdict_for(50), "迷子製造機。来た人を帰す気か？");
        assert_eq!(
            appearance_verdict_for(30),
            "量産顔に寄り始めてる。個性、どこ置いた？"
        );
        assert_eq!(card_verdict(70), "はい、Slopです");
        assert_eq!(score_color(10), "#46a758");
        assert_eq!(score_color(90), "#e5484d");
    }

    #[test]
    fn card_file_name_rules() {
        assert_eq!(
            build_card_file_name(Some("example.com"), 42),
            "viewslopper-example.com-42.png"
        );
        assert_eq!(
            build_card_file_name(Some("exa mple!.com"), 7),
            "viewslopper-exa-mple-.com-7.png"
        );
        assert_eq!(build_card_file_name(None, 7), "viewslopper-result-7.png");
        assert_eq!(
            build_card_file_name(Some(""), 7),
            "viewslopper-result-7.png"
        );
    }

    #[test]
    fn history_transforms() {
        let result = json!({
            "url": "https://a.example/", "title": "T", "score": 55, "grade": "C",
            "ux": { "friction": 30 }, "appearance": { "score": 70 }
        });
        let entry = to_history_entry(&result, 1000.0).expect("entry");
        assert_eq!(entry["savedAt"], json!(1000));
        assert_eq!(entry["uxFriction"], json!(30));
        assert_eq!(entry["appearanceScore"], json!(70));
        assert!(to_history_entry(&json!({ "score": 1 }), 0.0).is_none());

        let e1 = to_history_entry(&json!({ "url": "https://a/", "score": 1 }), 1.0).unwrap();
        let e2 = to_history_entry(&json!({ "url": "https://b/", "score": 2 }), 2.0).unwrap();
        let e1b = to_history_entry(&json!({ "url": "https://a/", "score": 9 }), 3.0).unwrap();
        let saved = history_after_save(&[e1, e2], Some(e1b));
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0]["score"], json!(9));
        assert_eq!(saved[1]["url"], json!("https://b/"));
        let removed = history_after_remove(&saved, 3.0);
        assert_eq!(removed.len(), 1);

        let raw = r#"[{"savedAt":1,"url":"u","score":2,"result":{}},{"bad":true}]"#;
        let parsed = parse_history(Some(raw));
        assert_eq!(parsed.len(), 1);
        assert!(parse_history(Some("not json")).is_empty());
        assert!(parse_history(None).is_empty());
    }

    #[test]
    fn ellipsize_rules() {
        assert_eq!(ellipsize("abc", 5), "abc");
        assert_eq!(ellipsize("abcdef", 4), "abc…");
    }
}
