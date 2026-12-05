//! 広告申請の純粋ロジック（原本: web/lib/ads-core.ts の検証部分）。
//! サーバー側 weblib/ads_core.rs と同じ規則だが、クライアントクレートは
//! 独立のためこちらにも持つ（表示・検証のみ。確定判定はサーバー側）。

/// 紹介文の上限（コードポイント数）。
pub const AD_TEXT_MAX: usize = 60;

/// 却下理由の選択肢（value, ラベル）。
pub const REJECT_REASONS: [(&str, &str); 6] = [
    ("spam", "スパム鯖と判断"),
    ("shop", "ショップ鯖と判断"),
    ("nsfw", "過度なNSFWと判断"),
    ("mismatch", "紹介文と実態の不一致"),
    ("screening", "自動スクリーニングによる却下"),
    ("other", "その他"),
];

/// 却下理由のラベルを引く。
pub fn reject_reason_label(value: &str) -> Option<&'static str> {
    REJECT_REASONS
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, label)| *label)
}

/// ステータスの表示ラベル（原本 AdsClient の STATUS_LABEL）。
pub fn status_label(status: &str) -> &'static str {
    match status {
        "pending" => "審査中",
        "approved" => "掲載中",
        "rejected" => "却下",
        "expired" => "掲載終了",
        "revoked" => "停止",
        _ => "",
    }
}

/// 紹介文の検証（原本 validateAdText）。Ok は trim 済み本文。
pub fn validate_ad_text(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("紹介文を入力してください".to_string());
    }
    if value.contains('\r') || value.contains('\n') {
        return Err("紹介文は1行で入力してください".to_string());
    }
    if value.chars().count() > AD_TEXT_MAX {
        return Err(format!("紹介文は{AD_TEXT_MAX}字以内で入力してください"));
    }
    let lower = value.to_lowercase();
    if lower.contains("http://") || lower.contains("https://") || lower.contains("www.") {
        return Err(
            "紹介文にURLは書けません（リンク先は招待リンクで指定してください）".to_string(),
        );
    }
    Ok(value.to_string())
}

fn is_invite_code(code: &str) -> bool {
    (2..=64).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 招待リンクの検証と正規化（原本 normalizeInviteUrl）。
/// Ok は `https://discord.gg/<コード>`。
pub fn normalize_invite_url(raw: &str) -> Result<String, String> {
    let error =
        || "招待リンクは discord.gg または discord.com/invite の形式で入力してください".to_string();
    let value = raw.trim();
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .unwrap_or(value);
    let code = if let Some(tail) = rest.strip_prefix("discord.gg/") {
        tail.strip_suffix('/').unwrap_or(tail)
    } else if let Some(tail) = rest.strip_prefix("discord.com/invite/") {
        tail.strip_suffix('/').unwrap_or(tail)
    } else {
        return Err(error());
    };
    if !is_invite_code(code) {
        return Err(error());
    }
    Ok(format!("https://discord.gg/{code}"))
}

/// ギルドアイコンのURL（原本 dashboard-core の guildIconUrl）。
/// ハッシュが無ければ None（呼び出し側で頭文字表示にする）。
pub fn guild_icon_url(guild_id: &str, icon: Option<&str>) -> Option<String> {
    let hash = icon.filter(|h| !h.is_empty())?;
    let ext = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!(
        "https://cdn.discordapp.com/icons/{guild_id}/{hash}.{ext}?size=64"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_text_rules() {
        assert_eq!(
            validate_ad_text("  "),
            Err("紹介文を入力してください".into())
        );
        assert_eq!(
            validate_ad_text("a\nb"),
            Err("紹介文は1行で入力してください".into())
        );
        assert_eq!(
            validate_ad_text(&"あ".repeat(61)),
            Err("紹介文は60字以内で入力してください".into())
        );
        assert!(validate_ad_text(&"あ".repeat(60)).is_ok());
        assert_eq!(
            validate_ad_text("見てね https://example.com"),
            Err("紹介文にURLは書けません（リンク先は招待リンクで指定してください）".into())
        );
        assert!(validate_ad_text("www.example.com も見てね").is_err());
        assert_eq!(validate_ad_text("  鯖です  ").unwrap(), "鯖です");
    }

    #[test]
    fn invite_url_rules() {
        assert_eq!(
            normalize_invite_url("discord.gg/abc-123").unwrap(),
            "https://discord.gg/abc-123"
        );
        assert_eq!(
            normalize_invite_url("https://discord.com/invite/xyz/").unwrap(),
            "https://discord.gg/xyz"
        );
        assert!(normalize_invite_url("https://example.com/abc").is_err());
        assert!(normalize_invite_url("discord.gg/a").is_err());
        assert!(normalize_invite_url("discord.gg/ab cd").is_err());
        assert!(normalize_invite_url("discord.gg/ab/extra").is_err());
        assert!(normalize_invite_url("").is_err());
    }

    #[test]
    fn icon_url_rules() {
        assert_eq!(
            guild_icon_url("42", Some("a_hash")).unwrap(),
            "https://cdn.discordapp.com/icons/42/a_hash.gif?size=64"
        );
        assert_eq!(
            guild_icon_url("42", Some("hash")).unwrap(),
            "https://cdn.discordapp.com/icons/42/hash.png?size=64"
        );
        assert!(guild_icon_url("42", None).is_none());
        assert!(guild_icon_url("42", Some("")).is_none());
    }
}
