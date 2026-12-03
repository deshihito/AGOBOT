//! ランキング等でのユーザー名解決（メンションを使わない通常表記用）。
//! 元: core/general/user_names.py
//!
//! 解決順: 保存名 → モジュール内キャッシュ（TTL 1時間）→ bot.get_user
//! → bot.fetch_user（最大25件）。fetch の実行は配線側の責務とし、
//! ここではフォールバック表記・キャッシュ・解決計画だけを移植する。
//! 全て失敗した場合のフォールバックは `ユーザー(…{ID下4桁})` で統一。
//! 時刻は monotonic 秒を注入する。

use std::collections::HashMap;

/// キャッシュの TTL（秒、原本 _CACHE_TTL）。
pub const CACHE_TTL: f64 = 3600.0;
/// fetch する未解決分の上限（原本 _MAX_FETCH）。
pub const MAX_FETCH: usize = 25;
/// キャッシュ掃除を発動するサイズ（原本 _CACHE_SWEEP_SIZE）。
pub const CACHE_SWEEP_SIZE: usize = 8192;

/// 名前が一切解決できない場合の統一フォールバック表記
/// （Python 版 fallback_name: str(user_id) の末尾4文字を 0 埋め）。
pub fn fallback_name(user_id: &str) -> String {
    let tail: String = {
        let chars: Vec<char> = user_id.chars().collect();
        let start = chars.len().saturating_sub(4);
        chars[start..].iter().collect()
    };
    format!("ユーザー(…{})", tail.pad_to_width(4))
}

trait PadToWidth {
    fn pad_to_width(&self, width: usize) -> String;
}

impl PadToWidth for String {
    /// Python の str.rjust(4, '0') 相当（左を '0' で埋める）。
    fn pad_to_width(&self, width: usize) -> String {
        let len = self.chars().count();
        if len >= width {
            self.clone()
        } else {
            format!("{}{}", "0".repeat(width - len), self)
        }
    }
}

/// ユーザー ID の解釈（Python 版 int(user_id) の近似）。
/// 前後の空白と符号を許すが、アンダースコア区切りや Unicode 数字は
/// 対象外（既知の差分）。
pub fn parse_user_id(raw: &str) -> Option<i64> {
    raw.trim().parse::<i64>().ok()
}

/// 表示名キャッシュ（原本 _CACHE と _cache_get / _cache_put）。
#[derive(Debug, Default)]
pub struct NameCache {
    entries: HashMap<i64, (String, f64)>,
}

impl NameCache {
    pub fn new() -> Self {
        Self::default()
    }
    /// キャッシュ引き。期限切れは捨てて None（原本 _cache_get）。
    pub fn get(&mut self, user_id: i64, now: f64) -> Option<String> {
        let (name, saved_at) = self.entries.get(&user_id)?;
        if now - saved_at > CACHE_TTL {
            self.entries.remove(&user_id);
            return None;
        }
        Some(name.clone())
    }
    /// キャッシュ入れ（原本 _cache_put）。空名は入れない。
    /// サイズが閾値以上なら、入れる前に期限切れ分をまとめて掃除する。
    pub fn put(&mut self, user_id: i64, name: &str, now: f64) {
        if name.is_empty() {
            return;
        }
        if self.entries.len() >= CACHE_SWEEP_SIZE {
            self.entries
                .retain(|_, (_, saved_at)| now - *saved_at <= CACHE_TTL);
        }
        self.entries.insert(user_id, (name.to_string(), now));
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 同期文脈用: fetch せず、保存名／キャッシュ／bot.get_user だけで
/// 解決する（Python 版 cached_display_name）。
/// bot_user_name は bot.get_user(uid) の表示名（引けなければ None）。
pub fn cached_display_name(
    cache: &mut NameCache,
    user_id_raw: &str,
    stored: Option<&str>,
    bot_user_name: Option<&str>,
    now: f64,
) -> String {
    let Some(uid) = parse_user_id(user_id_raw) else {
        return fallback_name(user_id_raw);
    };
    if let Some(stored) = stored.filter(|s| !s.is_empty()) {
        cache.put(uid, stored, now);
        return stored.to_string();
    }
    if let Some(name) = cache.get(uid, now) {
        return name;
    }
    if let Some(name) = bot_user_name.filter(|s| !s.is_empty()) {
        cache.put(uid, name, now);
        return name.to_string();
    }
    fallback_name(&uid.to_string())
}

/// 一括解決の計画（Python 版 resolve_display_names の fetch 前まで）。
/// stored は保存名（キー: ユーザー ID の文字列表現）。
/// 戻り値は (解決済み, fetch が必要な未解決分) で、どちらも入力順。
pub fn resolve_plan(
    cache: &mut NameCache,
    user_ids: &[&str],
    stored: &HashMap<String, String>,
    bot_user_names: &HashMap<i64, String>,
    now: f64,
) -> (Vec<(i64, String)>, Vec<i64>) {
    let mut result: Vec<(i64, String)> = Vec::new();
    let mut pending: Vec<i64> = Vec::new();
    for raw in user_ids {
        let Some(uid) = parse_user_id(raw) else {
            continue; // 解釈できない ID は結果に含めない（原本どおり）
        };
        if result.iter().any(|(id, _)| *id == uid) || pending.contains(&uid) {
            continue;
        }
        if let Some(name) = stored.get(&uid.to_string()).filter(|s| !s.is_empty()) {
            let name = name.clone();
            cache.put(uid, &name, now);
            result.push((uid, name));
            continue;
        }
        if let Some(name) = cache.get(uid, now) {
            result.push((uid, name));
            continue;
        }
        if let Some(name) = bot_user_names.get(&uid).filter(|s| !s.is_empty()) {
            let name = name.clone();
            cache.put(uid, &name, now);
            result.push((uid, name));
            continue;
        }
        pending.push(uid);
    }
    (result, pending)
}

/// fetch 結果の反映（Python 版 resolve_display_names の後半）。
/// fetch は未解決分の先頭 MAX_FETCH 件だけが対象で、残りと fetch
/// 失敗分はフォールバック表記になる。fetched は uid → 表示名
/// （失敗は None または欠落）。
pub fn apply_fetched(
    cache: &mut NameCache,
    mut result: Vec<(i64, String)>,
    pending: &[i64],
    fetched: &HashMap<i64, Option<String>>,
    now: f64,
) -> Vec<(i64, String)> {
    for uid in pending.iter().take(MAX_FETCH) {
        if let Some(Some(name)) = fetched.get(uid) {
            if !name.is_empty() {
                cache.put(*uid, name, now);
                result.push((*uid, name.clone()));
            }
        }
    }
    for uid in pending {
        if !result.iter().any(|(id, _)| id == uid) {
            result.push((*uid, fallback_name(&uid.to_string())));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_name_matches_python() {
        // オラクル（原本実行）で採取した5ケース。
        assert_eq!(fallback_name("123456789"), "ユーザー(…6789)");
        assert_eq!(fallback_name("42"), "ユーザー(…0042)");
        assert_eq!(fallback_name("987654321"), "ユーザー(…4321)");
        assert_eq!(fallback_name("0"), "ユーザー(…0000)");
        assert_eq!(fallback_name("7"), "ユーザー(…0007)");
    }

    #[test]
    fn cache_ttl_and_empty_name() {
        let mut cache = NameCache::new();
        cache.put(1, "", 0.0);
        assert!(cache.is_empty()); // 空名は入らない
        cache.put(1, "名前", 100.0);
        assert_eq!(cache.get(1, 100.0 + 3600.0).as_deref(), Some("名前"));
        // TTL を超えたら捨てる。
        assert_eq!(cache.get(1, 100.0 + 3600.1), None);
        assert!(cache.is_empty());
    }

    #[test]
    fn cache_sweep_only_expired() {
        let mut cache = NameCache::new();
        for i in 0..CACHE_SWEEP_SIZE as i64 {
            cache.put(i, "old", 0.0);
        }
        // 閾値到達後の put で期限切れが掃除される。
        cache.put(99999, "new", 7200.0);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(99999, 7200.0).as_deref(), Some("new"));
    }

    #[test]
    fn cached_display_name_order() {
        let mut cache = NameCache::new();
        // 解釈できない ID はそのままフォールバック。
        assert_eq!(
            cached_display_name(&mut cache, "abc", None, None, 0.0),
            "ユーザー(…0abc)"
        );
        // 保存名が最優先で、キャッシュにも入る。
        assert_eq!(
            cached_display_name(&mut cache, "123456", Some("保存名"), Some("Bot名"), 0.0),
            "保存名"
        );
        // 次はキャッシュから返る。
        assert_eq!(
            cached_display_name(&mut cache, "123456", None, None, 1.0),
            "保存名"
        );
        // bot.get_user の名前。
        assert_eq!(
            cached_display_name(&mut cache, "777", None, Some("Bot名"), 0.0),
            "Bot名"
        );
        // どれも無ければフォールバック。
        assert_eq!(
            cached_display_name(&mut cache, "42", None, None, 0.0),
            "ユーザー(…0042)"
        );
    }

    #[test]
    fn resolve_plan_and_apply_fetched() {
        let mut cache = NameCache::new();
        let mut stored = HashMap::new();
        stored.insert("10".to_string(), "保存10".to_string());
        let mut bot_names = HashMap::new();
        bot_names.insert(20_i64, "Bot20".to_string());
        let (result, pending) = resolve_plan(
            &mut cache,
            &["10", "20", "30", "30", "xx", "40"],
            &stored,
            &bot_names,
            0.0,
        );
        assert_eq!(
            result,
            vec![(10, "保存10".to_string()), (20, "Bot20".to_string())]
        );
        assert_eq!(pending, vec![30, 40]);
        let mut fetched = HashMap::new();
        fetched.insert(30_i64, Some("Fetch30".to_string()));
        fetched.insert(40_i64, None);
        let result = apply_fetched(&mut cache, result, &pending, &fetched, 1.0);
        assert_eq!(
            result,
            vec![
                (10, "保存10".to_string()),
                (20, "Bot20".to_string()),
                (30, "Fetch30".to_string()),
                (40, "ユーザー(…0040)".to_string()),
            ]
        );
        assert_eq!(MAX_FETCH, 25);
    }
}
