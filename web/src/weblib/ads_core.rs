//! 広告申請システムの純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/ads-core.ts。レコードは bot_kv の partner_ads
//! 名前空間に「1申請＝1キー」で置く。掲載期限は撤廃済みで、実効ステータスに
//! expired が返ることはない（型と正規化にだけ残す）。

use serde_json::{json, Map, Value};

pub const AD_TEXT_MAX: usize = 60;
pub const AD_GLOBAL_APPROVED_LIMIT: usize = 20;

pub const REJECT_REASONS: [&str; 6] = ["spam", "shop", "nsfw", "mismatch", "screening", "other"];

const SCREENING_CRITERIA: [&str; 4] = ["spam", "shop", "nsfw", "mismatch"];

/// 原本: AdScreening。
#[derive(Debug, Clone, PartialEq)]
pub struct AdScreening {
    /// "done" | "unavailable"
    pub status: String,
    pub at: String,
    pub model: String,
    /// 観点ごとの判定（"suspect" | "clear" | "unknown"）。
    pub verdicts: Map<String, Value>,
    pub flagged: bool,
}

impl AdScreening {
    pub fn to_value(&self) -> Value {
        json!({
            "status": self.status,
            "at": self.at,
            "model": self.model,
            "verdicts": self.verdicts,
            "flagged": self.flagged,
        })
    }
}

/// 原本: AdApplication。
#[derive(Debug, Clone, PartialEq)]
pub struct AdApplication {
    pub id: String,
    pub guild_id: String,
    pub guild_name: String,
    pub applicant_user_id: String,
    pub text: String,
    pub url: String,
    /// "pending" | "approved" | "rejected" | "expired" | "revoked"
    pub status: String,
    pub screening: Option<AdScreening>,
    pub created_at: String,
    pub reviewed_at: Option<String>,
    pub reviewed_by: Option<String>,
    pub reject_reason: Option<String>,
    pub reject_note: Option<String>,
    /// "bot_removed" | "manual" | null
    pub revoke_reason: Option<String>,
    pub expires_at: Option<String>,
}

impl AdApplication {
    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "guild_id": self.guild_id,
            "guild_name": self.guild_name,
            "applicant_user_id": self.applicant_user_id,
            "text": self.text,
            "url": self.url,
            "status": self.status,
            "screening": self.screening.as_ref().map(|s| s.to_value()),
            "created_at": self.created_at,
            "reviewed_at": self.reviewed_at,
            "reviewed_by": self.reviewed_by,
            "reject_reason": self.reject_reason,
            "reject_note": self.reject_note,
            "revoke_reason": self.revoke_reason,
            "expires_at": self.expires_at,
        })
    }

    /// 実効ステータスを差し替えた表示用 JSON（原本の `{ ...app, status }`）。
    pub fn to_value_with_status(&self, status: &str) -> Value {
        let mut value = self.to_value();
        value["status"] = Value::String(status.to_string());
        value
    }
}

fn str_field(record: &Map<String, Value>, key: &str) -> String {
    record
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn str_or_null(record: &Map<String, Value>, key: &str) -> Option<String> {
    match record.get(key).and_then(|v| v.as_str()) {
        Some(s) if !s.is_empty() => Some(s.to_string()),
        _ => None,
    }
}

/// 原本: normalizeScreening。
fn normalize_screening(raw: Option<&Value>) -> Option<AdScreening> {
    let s = raw?.as_object()?;
    let status = s.get("status").and_then(|v| v.as_str())?;
    if status != "done" && status != "unavailable" {
        return None;
    }
    let empty = Map::new();
    let raw_verdicts = s
        .get("verdicts")
        .and_then(|v| v.as_object())
        .unwrap_or(&empty);
    let mut verdicts = Map::new();
    for criterion in SCREENING_CRITERIA {
        let verdict = match raw_verdicts.get(criterion).and_then(|v| v.as_str()) {
            Some(v @ "suspect") => v,
            Some(v @ "clear") => v,
            _ => "unknown",
        };
        verdicts.insert(criterion.to_string(), Value::String(verdict.to_string()));
    }
    let flagged = verdicts.values().any(|v| v.as_str() == Some("suspect"));
    Some(AdScreening {
        status: status.to_string(),
        at: s
            .get("at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        model: s
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        verdicts,
        flagged,
    })
}

/// bot_kv から読んだ生値を AdApplication に寄せる。想定外の形なら None。
/// 原本: normalizeApplication。
pub fn normalize_application(key: &str, raw: &Value) -> Option<AdApplication> {
    let record = raw.as_object()?;
    let status = str_field(record, "status");
    if !["pending", "approved", "rejected", "expired", "revoked"].contains(&status.as_str()) {
        return None;
    }
    if str_field(record, "guild_id").is_empty()
        || str_field(record, "text").is_empty()
        || str_field(record, "url").is_empty()
    {
        return None;
    }
    let id = str_field(record, "id");
    let reject_reason = match record.get("reject_reason").and_then(|v| v.as_str()) {
        Some(r) if REJECT_REASONS.contains(&r) => Some(r.to_string()),
        _ => None,
    };
    let revoke_reason = match record.get("revoke_reason").and_then(|v| v.as_str()) {
        Some(r @ ("manual" | "bot_removed")) => Some(r.to_string()),
        _ => None,
    };
    Some(AdApplication {
        id: if id.is_empty() { key.to_string() } else { id },
        guild_id: str_field(record, "guild_id"),
        guild_name: str_field(record, "guild_name"),
        applicant_user_id: str_field(record, "applicant_user_id"),
        text: str_field(record, "text"),
        url: str_field(record, "url"),
        status,
        screening: normalize_screening(record.get("screening")),
        created_at: str_field(record, "created_at"),
        reviewed_at: str_or_null(record, "reviewed_at"),
        reviewed_by: str_or_null(record, "reviewed_by"),
        reject_reason,
        reject_note: str_or_null(record, "reject_note"),
        revoke_reason,
        expires_at: str_or_null(record, "expires_at"),
    })
}

/// 紹介文: 60字以内・1行・URL不可。原本: validateAdText。
/// 字数は JS の [...value].length（コードポイント数）で数える。
pub fn validate_ad_text(raw: Option<&Value>) -> Result<String, String> {
    let Some(raw) = raw.and_then(|v| v.as_str()) else {
        return Err("紹介文を入力してください".to_string());
    };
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

/// 招待コード部分の検証（^[A-Za-z0-9-]{2,64}$）。
fn is_invite_code(code: &str) -> bool {
    (2..=64).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// 招待リンク: discord.gg/<コード> / discord.com/invite/<コード> のみ。
/// https://discord.gg/<コード> に正規化する。原本: normalizeInviteUrl。
pub fn normalize_invite_url(raw: Option<&Value>) -> Result<String, String> {
    let error =
        || "招待リンクは discord.gg または discord.com/invite の形式で入力してください".to_string();
    let Some(raw) = raw.and_then(|v| v.as_str()) else {
        return Err("招待リンクを入力してください".to_string());
    };
    let value = raw.trim();
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .unwrap_or(value);
    let code = if let Some(code) = rest.strip_prefix("discord.gg/") {
        code.strip_suffix('/').unwrap_or(code)
    } else if let Some(code) = rest.strip_prefix("discord.com/invite/") {
        code.strip_suffix('/').unwrap_or(code)
    } else {
        return Err(error());
    };
    if !is_invite_code(code) {
        return Err(error());
    }
    Ok(format!("https://discord.gg/{code}"))
}

/// 却下入力: 理由分類は必須、other のときは自由文も必須。自由文は500字まで。
/// 原本: validateRejectInput。戻り値は (reason, note)。
pub fn validate_reject_input(
    reason: Option<&Value>,
    note: Option<&Value>,
) -> Result<(String, Option<String>), String> {
    let reason = reason.and_then(|v| v.as_str()).unwrap_or("");
    if !REJECT_REASONS.contains(&reason) {
        return Err("却下理由を選んでください".to_string());
    }
    let note_text = note.and_then(|v| v.as_str()).unwrap_or("").trim();
    if note_text.encode_utf16().count() > 500 {
        return Err("却下理由の補足は500字以内で入力してください".to_string());
    }
    if reason == "other" && note_text.is_empty() {
        return Err("「その他」の場合は理由を入力してください".to_string());
    }
    Ok((
        reason.to_string(),
        if note_text.is_empty() {
            None
        } else {
            Some(note_text.to_string())
        },
    ))
}

/// 申請ID: 作成時刻（ミリ秒）＋ギルドID＋ランダム。原本: newApplicationId。
pub fn new_application_id(now_ms: i64, guild_id: &str, random_hex: &str) -> String {
    format!("{now_ms}_{guild_id}_{random_hex}")
}

/// 表示・配信の実効ステータス。原本: effectiveStatus。
/// approved でも registry_ids が渡され対象ギルドが含まれなければ revoked。
pub fn effective_status(
    app: &AdApplication,
    registry_ids: Option<&std::collections::HashSet<String>>,
) -> String {
    if app.status != "approved" {
        return app.status.clone();
    }
    if let Some(ids) = registry_ids {
        if !ids.contains(&app.guild_id) {
            return "revoked".to_string();
        }
    }
    "approved".to_string()
}

/// そのギルドで新規申請を作れるか（pending が既にあれば作れない）。
/// 原本: canCreateForGuild。
pub fn can_create_for_guild(apps: &[AdApplication], guild_id: &str) -> bool {
    !apps
        .iter()
        .any(|app| app.guild_id == guild_id && app.status == "pending")
}

/// 掲載中（実効 approved）の件数。原本: countActiveApproved。
pub fn count_active_approved(
    apps: &[AdApplication],
    registry_ids: Option<&std::collections::HashSet<String>>,
) -> usize {
    apps.iter()
        .filter(|app| effective_status(app, registry_ids) == "approved")
        .count()
}

/// 承認してよいか（全体上限20件・先着）。原本: canApprove。
pub fn can_approve(
    apps: &[AdApplication],
    registry_ids: Option<&std::collections::HashSet<String>>,
) -> bool {
    count_active_approved(apps, registry_ids) < AD_GLOBAL_APPROVED_LIMIT
}

/// オーナー判定（純粋関数）。原本: isOwnerUser。
pub fn is_owner_user(user_id: Option<&str>, owner_id: Option<&str>) -> bool {
    match (user_id, owner_id) {
        (Some(user), Some(owner)) => !owner.is_empty() && !user.is_empty() && user == owner,
        _ => false,
    }
}

/// スクリーニング未実施を表すレコード。原本: unavailableScreening。
pub fn unavailable_screening(at: &str) -> AdScreening {
    let mut verdicts = Map::new();
    for criterion in SCREENING_CRITERIA {
        verdicts.insert(criterion.to_string(), Value::String("unknown".to_string()));
    }
    AdScreening {
        status: "unavailable".to_string(),
        at: at.to_string(),
        model: String::new(),
        verdicts,
        flagged: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_text_validation() {
        assert_eq!(
            validate_ad_text(Some(&json!("  楽しい鯖です  "))).unwrap(),
            "楽しい鯖です"
        );
        assert!(validate_ad_text(None).is_err());
        assert!(validate_ad_text(Some(&json!(""))).is_err());
        assert!(validate_ad_text(Some(&json!("a\nb"))).is_err());
        let long = "あ".repeat(61);
        assert!(validate_ad_text(Some(&json!(long))).is_err());
        let exact = "あ".repeat(60);
        assert!(validate_ad_text(Some(&json!(exact))).is_ok());
        assert!(validate_ad_text(Some(&json!("see https://example.com"))).is_err());
        assert!(validate_ad_text(Some(&json!("www.example.com"))).is_err());
    }

    #[test]
    fn invite_url_normalization() {
        assert_eq!(
            normalize_invite_url(Some(&json!("discord.gg/abcd"))).unwrap(),
            "https://discord.gg/abcd"
        );
        assert_eq!(
            normalize_invite_url(Some(&json!("https://discord.com/invite/xyz-1/"))).unwrap(),
            "https://discord.gg/xyz-1"
        );
        assert!(normalize_invite_url(Some(&json!("https://example.com/abcd"))).is_err());
        assert!(normalize_invite_url(Some(&json!("discord.gg/a"))).is_err());
        assert!(normalize_invite_url(Some(&json!("discord.gg/ab cd"))).is_err());
        assert!(normalize_invite_url(None).is_err());
    }

    #[test]
    fn reject_input_validation() {
        assert_eq!(
            validate_reject_input(Some(&json!("spam")), None).unwrap(),
            ("spam".to_string(), None)
        );
        assert!(validate_reject_input(Some(&json!("bogus")), None).is_err());
        assert!(validate_reject_input(Some(&json!("other")), Some(&json!("  "))).is_err());
        assert_eq!(
            validate_reject_input(Some(&json!("other")), Some(&json!(" 理由 "))).unwrap(),
            ("other".to_string(), Some("理由".to_string()))
        );
    }

    #[test]
    fn normalize_and_status() {
        let raw = json!({
            "guild_id": "111", "guild_name": "鯖", "text": "紹介", "url": "https://discord.gg/x",
            "status": "approved", "applicant_user_id": "9",
            "screening": {"status": "done", "at": "t", "model": "m",
                          "verdicts": {"spam": "suspect", "shop": "clear"}},
            "reject_reason": "bogus", "revoke_reason": "manual",
        });
        let app = normalize_application("key1", &raw).unwrap();
        assert_eq!(app.id, "key1");
        assert_eq!(app.reject_reason, None);
        assert_eq!(app.revoke_reason.as_deref(), Some("manual"));
        let screening = app.screening.as_ref().unwrap();
        assert!(screening.flagged);
        assert_eq!(screening.verdicts["nsfw"], json!("unknown"));

        // registry に無い approved は revoked 扱い。
        let ids: std::collections::HashSet<String> = ["222".to_string()].into_iter().collect();
        assert_eq!(effective_status(&app, Some(&ids)), "revoked");
        let ids: std::collections::HashSet<String> = ["111".to_string()].into_iter().collect();
        assert_eq!(effective_status(&app, Some(&ids)), "approved");
        assert_eq!(effective_status(&app, None), "approved");

        // 形式が壊れていれば落ちる。
        assert!(normalize_application("k", &json!({"status": "pending"})).is_none());
        assert!(normalize_application(
            "k",
            &json!({"status": "weird", "guild_id": "1", "text": "t", "url": "u"})
        )
        .is_none());
    }

    #[test]
    fn create_and_approve_gates() {
        let mut apps = vec![];
        let raw = json!({
            "guild_id": "111", "text": "t", "url": "u", "status": "pending",
        });
        apps.push(normalize_application("a", &raw).unwrap());
        assert!(!can_create_for_guild(&apps, "111"));
        assert!(can_create_for_guild(&apps, "222"));
        assert!(can_approve(&apps, None));
        assert_eq!(
            new_application_id(1700000000000, "111", "abcd"),
            "1700000000000_111_abcd"
        );
        assert!(is_owner_user(Some("42"), Some("42")));
        assert!(!is_owner_user(Some("42"), None));
        assert!(!is_owner_user(Some("42"), Some("")));
    }
}
