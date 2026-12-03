//! Bot ステータス（メンバー数表示）の集計と文面組み立て。
//! 元: core/support/status_updater/cog.py
//!
//! 対象外: presence の実更新・定期ループ・ログ設定。ここでは設定定数、
//! メンバー数の解決規則（1サーバー指定→全サーバー合計へのフォール
//! バック）、テンプレート整形、truncate、Activity の種別解決を移植する。

/// 表示形式（"playing" / "watching" / "listening" / "competing" / "custom"）。
pub const STATUS_MODE: &str = "playing";
/// 集計方法（"total" / "guild"）。
pub const STATUS_SOURCE: &str = "total";
/// 更新間隔（分）。原本は max(5.0, 10) の結果として 10。
pub const UPDATE_MINUTES: f64 = 10.0;
pub const TEXT_TEMPLATE: &str = "メンバー数: {count}人";

/// Activity の種別（discord.py の ActivityType / Game / CustomActivity 相当）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    Playing,
    Watching,
    Listening,
    Competing,
    Custom,
}

/// truncate_text: Discord の Activity 名用に長さを制限する
/// （limit 文字を超えたら limit-1 文字 + "…"）。
pub fn truncate_text(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_string();
    }
    let head: String = chars[..limit.saturating_sub(1)].iter().collect();
    format!("{head}…")
}

/// _build_activity の種別解決: 未対応の mode は playing に倒す
/// （戻り値の2つ目は「未対応 mode の警告を出すべきか」）。
pub fn resolve_activity_kind(mode: &str) -> (ActivityKind, bool) {
    match mode.to_lowercase().as_str() {
        "custom" => (ActivityKind::Custom, false),
        "watching" => (ActivityKind::Watching, false),
        "listening" => (ActivityKind::Listening, false),
        "competing" => (ActivityKind::Competing, false),
        "playing" => (ActivityKind::Playing, false),
        _ => (ActivityKind::Playing, true),
    }
}

/// _resolve_count の解決規則を、ギルド一覧の値で表したもの。
///
/// - source が "guild" で対象ギルドが見つかれば、そのメンバー数と名前。
/// - それ以外（対象が壊れている・見つからない・source が "total"）は
///   全サーバーの合計で、名前は None。
///
/// guilds は (id, member_count, name)。target は TARGET_GUILD_ID 相当
/// （文字列として解釈できなければ合計にフォールバックする）。
pub fn resolve_count(
    source: &str,
    target: Option<&str>,
    guilds: &[(i64, i64, &str)],
) -> (i64, Option<String>) {
    if source.to_lowercase() == "guild" {
        if let Some(target) = target {
            if let Ok(guild_id) = target.trim().parse::<i64>() {
                if let Some((_, count, name)) = guilds.iter().find(|(id, _, _)| *id == guild_id) {
                    return (*count, Some(name.to_string()));
                }
            }
        }
    }
    (guilds.iter().map(|(_, count, _)| count).sum(), None)
}

/// ステータス文面の組み立て: TEXT_TEMPLATE の {count} / {guild_name} /
/// {guild_count} を差し替える。guild_name が無いときは「Nサーバー」。
/// テンプレートに未知のプレースホルダがあるなど整形できない場合は
/// 既定文「メンバー数: {count}人」にフォールバックする（原本の except 節）。
/// 最後に 128 文字へ truncate する。
pub fn build_status_text(
    template: &str,
    count: i64,
    guild_name: Option<&str>,
    guild_count: usize,
) -> String {
    let guild_name_owned;
    let guild_name = match guild_name {
        Some(name) => name,
        None => {
            guild_name_owned = format!("{guild_count}サーバー");
            &guild_name_owned
        }
    };
    let formatted = format_template(template, count, guild_name, guild_count)
        .unwrap_or_else(|| format!("メンバー数: {count}人"));
    truncate_text(&formatted, 128)
}

/// str.format の最小再現: {count} {guild_name} {guild_count} のみ対応し、
/// それ以外の {...} があれば失敗（None）とする。
fn format_template(
    template: &str,
    count: i64,
    guild_name: &str,
    guild_count: usize,
) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let close = rest[open..].find('}')? + open;
        match &rest[open + 1..close] {
            "count" => out.push_str(&count.to_string()),
            "guild_name" => out.push_str(guild_name),
            "guild_count" => out.push_str(&guild_count.to_string()),
            _ => return None,
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// _update のスキップ判定: force でなく前回と同じ文言なら更新しない。
pub fn should_skip_update(force: bool, last_text: Option<&str>, text: &str) -> bool {
    !force && last_text == Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_cases() {
        // オラクル truncate（128 ちょうどはそのまま、129 は 127 + "…"）
        assert_eq!(
            truncate_text(&"a".repeat(200), 128),
            format!("{}…", "a".repeat(127))
        );
        assert_eq!(truncate_text("short", 128), "short");
        assert_eq!(truncate_text("", 128), "");
        assert_eq!(truncate_text(&"a".repeat(128), 128), "a".repeat(128));
        assert_eq!(
            truncate_text(&"a".repeat(129), 128),
            format!("{}…", "a".repeat(127))
        );
    }

    #[test]
    fn activity_kind_resolution() {
        assert_eq!(
            resolve_activity_kind("playing"),
            (ActivityKind::Playing, false)
        );
        assert_eq!(
            resolve_activity_kind("WATCHING"),
            (ActivityKind::Watching, false)
        );
        assert_eq!(
            resolve_activity_kind("listening"),
            (ActivityKind::Listening, false)
        );
        assert_eq!(
            resolve_activity_kind("competing"),
            (ActivityKind::Competing, false)
        );
        assert_eq!(
            resolve_activity_kind("custom"),
            (ActivityKind::Custom, false)
        );
        assert_eq!(
            resolve_activity_kind("bogus"),
            (ActivityKind::Playing, true)
        );
    }

    #[test]
    fn count_resolution() {
        let guilds = [(1, 100, "A"), (2, 50, "B")];
        assert_eq!(resolve_count("total", None, &guilds), (150, None));
        assert_eq!(
            resolve_count("guild", Some("2"), &guilds),
            (50, Some("B".to_string()))
        );
        // 見つからない・解釈できない対象は合計にフォールバック
        assert_eq!(resolve_count("guild", Some("99"), &guilds), (150, None));
        assert_eq!(resolve_count("guild", Some("abc"), &guilds), (150, None));
        assert_eq!(resolve_count("guild", None, &guilds), (150, None));
    }

    #[test]
    fn status_text_building() {
        assert_eq!(
            build_status_text(TEXT_TEMPLATE, 123, None, 3),
            "メンバー数: 123人"
        );
        assert_eq!(
            build_status_text(
                "{guild_name}: {count}人 / {guild_count}サーバー",
                50,
                Some("B"),
                2
            ),
            "B: 50人 / 2サーバー"
        );
        assert_eq!(
            build_status_text("{guild_name}: {count}人", 150, None, 3),
            "3サーバー: 150人"
        );
        // 未知のプレースホルダは既定文にフォールバック
        assert_eq!(
            build_status_text("{unknown}", 7, None, 1),
            "メンバー数: 7人"
        );
    }

    #[test]
    fn skip_rule() {
        assert!(should_skip_update(false, Some("x"), "x"));
        assert!(!should_skip_update(true, Some("x"), "x"));
        assert!(!should_skip_update(false, Some("x"), "y"));
        assert!(!should_skip_update(false, None, "x"));
    }
}
