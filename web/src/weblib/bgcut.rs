//! 背景透過（Web 一時リンク版）のサーバー側部品。
//!
//! 原本: deshihito/BOT web/lib/bgcut/bgcut.ts
//! トークン検証と、処理結果の bot_kv への受け渡しを行う。結果レコードの
//! 形式は Bot 側（core/general/bg_cutout.py の bgcut_result_post_plan）が
//! 期待する契約に合わせる。Bot は bgcut_results 名前空間をポーリングして
//! 発行元チャンネルへ公開投稿し、投稿後にキーを削除する。

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

use crate::db::bot_api::BotApiClient;
use crate::weblib::bgcut_core::{purpose_budget, BgCutPurpose};
use crate::weblib::bgcut_token::{verify_bgcut_token, BgCutTokenPayload, BgCutTokenStatus};
use crate::weblib::dashboard_core::int_token;

pub const BGCUT_RESULTS_NAMESPACE: &str = "bgcut_results";

/// 原本: getBgcutSession。検証鍵は BOT_API_KEY。
pub fn get_bgcut_session(token: &str, api_key: Option<&str>, now_seconds: i64) -> BgCutTokenStatus {
    verify_bgcut_token(token, api_key, now_seconds)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BgCutResultMeta {
    pub format: String,
    pub filename: String,
    pub width: f64,
    pub height: f64,
    pub in_bytes: f64,
    pub in_width: f64,
    pub in_height: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgCutSaveFailure {
    Duplicate,
    TooLarge,
    BadMeta,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BgCutResultSave {
    Saved,
    Failed(BgCutSaveFailure),
}

/// 原本: isValidMeta。
pub fn parse_valid_meta(meta: &Value, purpose: BgCutPurpose) -> Option<BgCutResultMeta> {
    let m = meta.as_object()?;
    let format = m.get("format").and_then(|v| v.as_str())?;
    if format != "PNG" && format != "GIF" {
        return None;
    }
    let expected_name = format!("{}.{}", purpose.as_str(), format.to_lowercase());
    if m.get("filename").and_then(|v| v.as_str()) != Some(expected_name.as_str()) {
        return None;
    }
    let positive = |key: &str| -> Option<f64> {
        let v = m.get(key).and_then(|v| v.as_f64())?;
        if v.is_finite() && v > 0.0 && v <= 100_000_000.0 {
            Some(v)
        } else {
            None
        }
    };
    let width = positive("width")?;
    let height = positive("height")?;
    let in_bytes = positive("inBytes")?;
    let in_width = positive("inWidth")?;
    let in_height = positive("inHeight")?;
    let notes_raw = m.get("notes").and_then(|v| v.as_array())?;
    if notes_raw.len() > 8 {
        return None;
    }
    let mut notes = Vec::new();
    for note in notes_raw {
        let s = note.as_str()?;
        // 原本の length は UTF-16 コードユニット数。
        if s.encode_utf16().count() > 200 {
            return None;
        }
        notes.push(s.to_string());
    }
    Some(BgCutResultMeta {
        format: format.to_string(),
        filename: expected_name,
        width,
        height,
        in_bytes,
        in_width,
        in_height,
        notes,
    })
}

/// 保存レコードの組み立て（原本 saveBgcutResult の record）。
/// ID は番兵文字列で載せ、API 境界で生の JSON 数値に戻す（Bot が整数で読む）。
pub fn build_result_record(
    payload: &BgCutTokenPayload,
    meta: &BgCutResultMeta,
    data: &[u8],
    now_seconds: i64,
) -> Value {
    json!({
        "status": "pending",
        "user_id": int_token(&payload.user_id),
        "guild_id": int_token(&payload.guild_id),
        "channel_id": int_token(&payload.channel_id),
        "purpose": payload.purpose.as_str(),
        "filename": meta.filename,
        "format": meta.format,
        "width": meta.width.trunc() as i64,
        "height": meta.height.trunc() as i64,
        "out_bytes": data.len() as u64,
        "in_bytes": meta.in_bytes.trunc() as i64,
        "in_width": meta.in_width.trunc() as i64,
        "in_height": meta.in_height.trunc() as i64,
        "notes": meta.notes,
        "data_b64": STANDARD.encode(data),
        "created_at": now_seconds,
    })
}

/// 結果を bot_kv に保存する。1ジョブ1回まで（既存キーがあれば duplicate）。
/// 原本: saveBgcutResult。DB エラーは Err（呼び出し側で 503 に倒す）。
pub async fn save_bgcut_result(
    client: &BotApiClient,
    payload: &BgCutTokenPayload,
    meta: &Value,
    data: &[u8],
    now_seconds: i64,
) -> Result<BgCutResultSave, crate::db::bot_api::BotApiError> {
    let Some(meta) = parse_valid_meta(meta, payload.purpose) else {
        return Ok(BgCutResultSave::Failed(BgCutSaveFailure::BadMeta));
    };
    if data.is_empty() || data.len() as u64 > purpose_budget(payload.purpose) {
        return Ok(BgCutResultSave::Failed(BgCutSaveFailure::TooLarge));
    }
    let existing = client
        .kv_get(BGCUT_RESULTS_NAMESPACE, &payload.job_id)
        .await?;
    if existing.is_some() {
        return Ok(BgCutResultSave::Failed(BgCutSaveFailure::Duplicate));
    }
    let record = build_result_record(payload, &meta, data, now_seconds);
    client
        .kv_set(BGCUT_RESULTS_NAMESPACE, &payload.job_id, record)
        .await?;
    Ok(BgCutResultSave::Saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::bgcut_token::BgCutTokenPayload;

    fn payload() -> BgCutTokenPayload {
        BgCutTokenPayload {
            user_id: "123456789012345678".to_string(),
            purpose: BgCutPurpose::Emoji,
            guild_id: "987654321098765432".to_string(),
            channel_id: "111222333444555666".to_string(),
            job_id: "job-abcdef".to_string(),
            expires_at: 2000.0,
        }
    }

    fn valid_meta() -> Value {
        json!({
            "format": "PNG",
            "filename": "emoji.png",
            "width": 128.9,
            "height": 128.0,
            "inBytes": 2048.0,
            "inWidth": 640.0,
            "inHeight": 480.0,
            "notes": ["ok"],
        })
    }

    #[test]
    fn meta_validation() {
        let meta = parse_valid_meta(&valid_meta(), BgCutPurpose::Emoji).unwrap();
        assert_eq!(meta.filename, "emoji.png");
        // 用途とファイル名が合わない。
        let mut wrong = valid_meta();
        wrong["filename"] = json!("sticker.png");
        assert!(parse_valid_meta(&wrong, BgCutPurpose::Emoji).is_none());
        // 形式が違う。
        let mut wrong = valid_meta();
        wrong["format"] = json!("WEBP");
        assert!(parse_valid_meta(&wrong, BgCutPurpose::Emoji).is_none());
        // 数値が範囲外・notes が長すぎる。
        let mut wrong = valid_meta();
        wrong["width"] = json!(0);
        assert!(parse_valid_meta(&wrong, BgCutPurpose::Emoji).is_none());
        let mut wrong = valid_meta();
        wrong["notes"] = json!(vec!["a"; 9]);
        assert!(parse_valid_meta(&wrong, BgCutPurpose::Emoji).is_none());
        let mut wrong = valid_meta();
        wrong["notes"] = json!(["x".repeat(201)]);
        assert!(parse_valid_meta(&wrong, BgCutPurpose::Emoji).is_none());
    }

    #[test]
    fn record_shape_matches_bot_contract() {
        let meta = parse_valid_meta(&valid_meta(), BgCutPurpose::Emoji).unwrap();
        let record = build_result_record(&payload(), &meta, &[1, 2, 3], 1234);
        assert_eq!(record["status"], json!("pending"));
        assert_eq!(record["user_id"], json!("#int:123456789012345678"));
        assert_eq!(record["guild_id"], json!("#int:987654321098765432"));
        assert_eq!(record["channel_id"], json!("#int:111222333444555666"));
        // Math.trunc の切り捨て。
        assert_eq!(record["width"], json!(128));
        assert_eq!(record["out_bytes"], json!(3));
        assert_eq!(record["data_b64"], json!("AQID"));
        assert_eq!(record["created_at"], json!(1234));
    }
}
