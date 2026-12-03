//! 元: core/general/ai/sarashina.py
//!
//! Sarashina API のキー解決とクールダウン計算。HTTP 呼び出しは対象外。
//! ここで扱うのは「どのキーをどの順に試すか」という解決ロジックだけで、
//! キー値そのものは配線側が保持する。

use super::{env_or, parse_py_float, Env};
use std::collections::HashMap;

/// 既定の接続先。
pub const DEFAULT_BASE_URL: &str = "https://api.sarashina.ai/v1";
/// TTS の声（57種）。先頭の aiku を既定にする。
pub const VOICES: [&str; 57] = [
    "aiku", "aika", "aoi", "arisa", "ayumi", "daichi", "haruka", "hiroto", "ichika", "kai",
    "kazuki", "keita", "kenji", "kenya", "kenta", "kentaro", "kotaro", "kyoka", "mai", "mana",
    "megu", "mikoto", "mizuki", "nagi", "nanami", "nana", "naoki", "nao", "natsumi", "nonoka",
    "nozomi", "osamu", "rei", "ren", "riku", "rina", "rinka", "ryuji", "ryota", "saki", "sakura",
    "satoshi", "sayaka", "shiori", "shota", "shun", "soma", "sotaro", "takumi", "tamaki",
    "tatsuya", "tsuyoshi", "yuki", "yuto", "yuma", "yuna", "yuya",
];
/// 既定の声。
pub const DEFAULT_VOICE: &str = VOICES[0];
/// TTS テキストの上限文字数。
pub const TTS_MAX_CHARS: usize = 1000;
/// 429 時の既定キークールダウン秒。
pub const DEFAULT_KEY_COOLDOWN_SECONDS: f64 = 3600.0;
/// キークールダウンの上限秒。
pub const MAX_KEY_COOLDOWN_SECONDS: f64 = 86400.0;

/// 接続先 URL（末尾スラッシュ除去、空なら既定）。
pub fn base_url(env: Env<'_>) -> String {
    let raw = env("SARASHINA_BASE_URL").unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        DEFAULT_BASE_URL.to_string()
    } else {
        trimmed.to_string()
    }
}

/// 文字起こしモデル（`SARASHINA_ASR_MODEL`、空なら既定）。
pub fn transcription_model(env: Env<'_>) -> String {
    let value = env_or(env, "SARASHINA_ASR_MODEL").trim().to_string();
    if value.is_empty() {
        "sarashina3.2-asr".to_string()
    } else {
        value
    }
}

/// TTS モデル（`SARASHINA_TTS_MODEL`、空なら既定）。
pub fn tts_model(env: Env<'_>) -> String {
    let value = env_or(env, "SARASHINA_TTS_MODEL").trim().to_string();
    if value.is_empty() {
        "sarashina3.2-tts".to_string()
    } else {
        value
    }
}

/// 利用可能な API キーを優先順に返す。
/// 主キー、番号付き予備（_2〜_10）、追加分（カンマ区切り）の順で、
/// 空白除去・空欄除外・重複除去する。
pub fn api_keys(env: Env<'_>) -> Vec<String> {
    let mut candidates: Vec<Option<String>> = vec![env("SARASHINA_API_KEY")];
    for i in 2..=10 {
        candidates.push(env(&format!("SARASHINA_API_KEY_{i}")));
    }
    for part in env_or(env, "SARASHINA_API_KEYS").split(',') {
        candidates.push(Some(part.to_string()));
    }
    let mut keys: Vec<String> = Vec::new();
    for candidate in candidates {
        let Some(candidate) = candidate else {
            continue;
        };
        let key = candidate.trim().to_string();
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// 先頭のキーを返す（未設定なら None）。
pub fn api_key(env: Env<'_>) -> Option<String> {
    api_keys(env).into_iter().next()
}

/// `Retry-After` からクールダウン秒を求める（解釈不能・未指定は既定値、
/// 範囲は 0〜86400 秒）。
pub fn retry_after_seconds(retry_after: Option<&str>) -> f64 {
    let Some(raw) = retry_after else {
        return DEFAULT_KEY_COOLDOWN_SECONDS;
    };
    if raw.is_empty() {
        return DEFAULT_KEY_COOLDOWN_SECONDS;
    }
    match parse_py_float(raw) {
        Some(value) => value.clamp(0.0, MAX_KEY_COOLDOWN_SECONDS),
        None => DEFAULT_KEY_COOLDOWN_SECONDS,
    }
}

/// 試行順の (キー番号, キー) 一覧。クールダウン中のキーは飛ばす。
/// 全キーがクールダウン中なら、終了が一番早いキーだけを試す。
/// キー番号は `api_keys` の 1 始まりの順序。
pub fn key_attempt_order(
    keys: &[String],
    cooldown_until: &HashMap<String, f64>,
    now: f64,
) -> Vec<(usize, String)> {
    if keys.is_empty() {
        return Vec::new();
    }
    let indexed: Vec<(usize, String)> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| (i + 1, k.clone()))
        .collect();
    let available: Vec<(usize, String)> = indexed
        .iter()
        .filter(|(_, k)| cooldown_until.get(k).copied().unwrap_or(0.0) <= now)
        .cloned()
        .collect();
    if !available.is_empty() {
        return available;
    }
    let earliest = indexed
        .iter()
        .min_by(|a, b| {
            let ka = cooldown_until.get(&a.1).copied().unwrap_or(0.0);
            let kb = cooldown_until.get(&b.1).copied().unwrap_or(0.0);
            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap();
    vec![earliest.clone()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    #[test]
    fn api_keys_order_matches_python() {
        // オラクル: sarashina_api_keys（ダミー値で解決順だけを固定）
        let env = env_from(&[
            ("SARASHINA_API_KEY", " main "),
            ("SARASHINA_API_KEY_2", "sub2"),
            ("SARASHINA_API_KEY_3", "main"),
            ("SARASHINA_API_KEY_5", "  "),
            ("SARASHINA_API_KEYS", "extra1, sub2 ,extra2"),
        ]);
        assert_eq!(api_keys(&env), ["main", "sub2", "extra1", "extra2"]);
        assert_eq!(api_key(&env).as_deref(), Some("main"));
        let env = env_from(&[]);
        assert_eq!(api_keys(&env), Vec::<String>::new());
        assert_eq!(api_key(&env), None);
    }

    #[test]
    fn retry_after_matches_python() {
        // オラクル: sarashina_retry_after
        assert_eq!(retry_after_seconds(None), 3600.0);
        assert_eq!(retry_after_seconds(Some("120")), 120.0);
        assert_eq!(retry_after_seconds(Some("99999999")), 86400.0);
        assert_eq!(retry_after_seconds(Some("-3")), 0.0);
        assert_eq!(retry_after_seconds(Some("abc")), 3600.0);
        assert_eq!(retry_after_seconds(Some("")), 3600.0);
    }

    #[test]
    fn voices_and_attempt_order() {
        assert_eq!(VOICES.len(), 57);
        assert_eq!(DEFAULT_VOICE, "aiku");
        assert_eq!(TTS_MAX_CHARS, 1000);
        let keys = vec!["k1".to_string(), "k2".to_string(), "k3".to_string()];
        let mut cooldown = HashMap::new();
        // クールダウン中は飛ばす
        cooldown.insert("k2".to_string(), 100.0);
        let order = key_attempt_order(&keys, &cooldown, 50.0);
        assert_eq!(order, vec![(1, "k1".to_string()), (3, "k3".to_string())]);
        // 全てクールダウン中なら一番早く終わるキーだけ
        cooldown.insert("k1".to_string(), 80.0);
        cooldown.insert("k3".to_string(), 120.0);
        let order = key_attempt_order(&keys, &cooldown, 50.0);
        assert_eq!(order, vec![(1, "k1".to_string())]);
        assert_eq!(key_attempt_order(&[], &cooldown, 0.0), Vec::new());
    }
}
