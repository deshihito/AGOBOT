//! 原本 web/lib/worldbox/nations.ts の parseNationsState のうち、g1 の
//! ルート（chat / metrics）が必要とする範囲だけの移植。
//!
//! chat は所有者キー → 所属国 ID、metrics は所属キー集合だけを使うため、
//! 国そのものの検証（parseNation）も所属の有効判定に必要な範囲で再現する。
//! 国家まわりの正は g4 担当の nations 移植側。

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::mapgen::WORLD_COORD_LIMIT;

pub const NATIONS_STATE_VERSION: i64 = 2;

const NATION_PALETTE: [&str; 10] = [
    "#e5484d", "#f76b15", "#ffb224", "#46a758", "#12a594", "#0091ff", "#6e56cf", "#d6409f",
    "#8d6e63", "#697177",
];

/// 原本 asRecord（文字列は JSON として解釈し、オブジェクトだけを受ける）。
/// 借用できない文字列ケースのため、解釈済み Value を返す。
fn as_record(raw: &Value) -> Option<Value> {
    let data = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    if data.is_object() {
        Some(data)
    } else {
        None
    }
}

/// 原本 parseNation の有効判定（所属の解決に効く範囲）。
fn parse_nation_guild_id(raw: &Value) -> Option<String> {
    if !raw.is_object() {
        return None;
    }
    let guild_id = raw.get("guildId")?.as_str()?;
    if guild_id.is_empty() || !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let name = raw.get("name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    let color = raw.get("color")?.as_str()?;
    if !NATION_PALETTE.contains(&color) {
        return None;
    }
    let king_key = raw.get("kingKey")?.as_str()?;
    if king_key.is_empty() {
        return None;
    }
    let cap = raw.get("capital")?;
    let cx = cap.get("x")?.as_f64()?;
    let cy = cap.get("y")?.as_f64()?;
    if !cx.is_finite() || !cy.is_finite() {
        return None;
    }
    if (cx.floor()).abs() > WORLD_COORD_LIMIT || (cy.floor()).abs() > WORLD_COORD_LIMIT {
        return None;
    }
    let created_at = raw.get("createdAt")?.as_f64()?;
    if !created_at.is_finite() {
        return None;
    }
    Some(guild_id.to_string())
}

/// 原本 parseNationsState。戻り値は 所有者キー → 所属（国 ID と役職）。
pub fn parse_nations_members(
    raw_nations: &Value,
    raw_members: &Value,
) -> HashMap<String, (String, String)> {
    let mut members = HashMap::new();
    let Some(wrapped) = as_record(raw_nations) else {
        return members;
    };
    if wrapped.get("v").and_then(|v| v.as_f64()) != Some(NATIONS_STATE_VERSION as f64) {
        return members;
    }
    let mut nation_ids: HashSet<String> = HashSet::new();
    if let Some(nations_raw) = wrapped.get("nations").and_then(|v| v.as_object()) {
        for raw in nations_raw.values() {
            if let Some(guild_id) = parse_nation_guild_id(raw) {
                nation_ids.insert(guild_id);
            }
        }
    }
    let members_data = as_record(raw_members);
    if let Some(members_raw) = members_data.as_ref().and_then(|v| v.as_object()) {
        for (owner_key, raw) in members_raw {
            if !raw.is_object() {
                continue;
            }
            let Some(nation_id) = raw.get("nationId").and_then(|v| v.as_str()) else {
                continue;
            };
            if !nation_ids.contains(nation_id) {
                continue;
            }
            let role = raw.get("role").and_then(|v| v.as_str()).unwrap_or("");
            if !matches!(role, "king" | "minister" | "citizen") {
                continue;
            }
            members.insert(owner_key.clone(), (nation_id.to_string(), role.to_string()));
        }
    }
    members
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn members_require_valid_nation_and_role() {
        let nations = json!({
            "v": 2,
            "nations": {
                "111": {
                    "guildId": "111", "name": "国", "color": "#e5484d",
                    "kingKey": "discord:1", "capital": { "x": 1, "y": 2 }, "createdAt": 5
                }
            }
        });
        let members = json!({
            "discord:1": { "nationId": "111", "role": "king" },
            "discord:2": { "nationId": "999", "role": "citizen" },
            "discord:3": { "nationId": "111", "role": "bad" }
        });
        let parsed = parse_nations_members(&nations, &members);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed["discord:1"].0, "111");
        // 版が違うと丸ごと破棄。
        let old = json!({ "v": 1, "nations": {} });
        assert!(parse_nations_members(&old, &members).is_empty());
    }
}
