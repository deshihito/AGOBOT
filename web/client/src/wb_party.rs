//! WORLD BOX のパーティ編成（純粋ロジック＋クライアント側 API 形状）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/party.ts（138 行）を完全移植。
//! 編成はダンジョン入口の前だけ（場面単位で、永続化しない）。
//! リーダー + 最大3人 = 4人まで。ユニオンが違っても組める。ルートは全て個人別。
//! 保存・索引はサーバー側（party-online.ts 相当）が正であり、ここでは
//! 編成規則・検証・WorldBoxClient が使う GET/POST の形状だけを担う。

use serde_json::{json, Value};

use crate::net::encode_uri_component;
use crate::wb_profile::is_adventure_role_id;

/// パーティの最大人数（リーダー込み）。
pub const MAX_PARTY_MEMBERS: usize = 4;
/// 招待の有効期限。
pub const PARTY_INVITE_TTL_MS: f64 = 60_000.0;

#[derive(Clone, PartialEq, Debug)]
pub struct PartyMember {
    pub owner_key: String,
    pub name: String,
    pub role: String,
    pub rank: i64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PartyInvite {
    pub to_key: String,
    pub name: String,
    pub at: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PartyEntrance {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Party {
    pub id: String,
    pub leader_key: String,
    /// 編成したダンジョン入口（ワールド座標）。
    pub entrance: PartyEntrance,
    pub members: Vec<PartyMember>,
    pub invites: Vec<PartyInvite>,
    pub created_at: f64,
}

/// JS の charCodeAt 単位で数えた文字列長に合わせるための切り捨て。
fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

/// JS の Math.imul(h, 31) + charCodeAt を i32 ラップで再現する。
fn js_hash36(leader_key: &str, now: i64) -> String {
    let s = format!("{leader_key}:{now}");
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    let unsigned = h as u32;
    // (h >>> 0).toString(36) と (now % 1296).toString(36) の連結。
    // JS の % は剰余（符号は被除数側）だが、now は時刻のため非負を前提にする。
    format!(
        "p{}{}",
        to_base36(unsigned as u64),
        to_base36((now.rem_euclid(1296)) as u64)
    )
}

fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut digits = Vec::new();
    while n > 0 {
        let d = (n % 36) as u8;
        digits.push(if d < 10 {
            (b'0' + d) as char
        } else {
            (b'a' + (d - 10)) as char
        });
        n /= 36;
    }
    digits.iter().rev().collect()
}

pub fn make_party_id(leader_key: &str, now: i64) -> String {
    js_hash36(leader_key, now)
}

/// ダンジョンのセッションキー（パーティ ID、ソロは solo:<ownerKey>）。
pub fn party_key_of(party: Option<&Party>, owner_key: &str) -> String {
    match party {
        Some(p) => p.id.clone(),
        None => format!("solo:{owner_key}"),
    }
}

pub fn create_party(id: String, leader: PartyMember, entrance: PartyEntrance, now: f64) -> Party {
    Party {
        leader_key: leader.owner_key.clone(),
        id,
        entrance,
        members: vec![leader],
        invites: Vec::new(),
        created_at: now,
    }
}

pub fn is_party_member(party: &Party, owner_key: &str) -> bool {
    party.members.iter().any(|m| m.owner_key == owner_key)
}

pub fn is_party_leader(party: &Party, owner_key: &str) -> bool {
    party.leader_key == owner_key
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartyJoinError {
    Full,
    AlreadyMember,
}

impl PartyJoinError {
    pub fn as_str(&self) -> &'static str {
        match self {
            PartyJoinError::Full => "full",
            PartyJoinError::AlreadyMember => "already_member",
        }
    }
}

/// 参加する。成功したら新しい Party、失敗したら理由を返す。
pub fn join_party(party: &Party, member: PartyMember) -> Result<Party, PartyJoinError> {
    if is_party_member(party, &member.owner_key) {
        return Err(PartyJoinError::AlreadyMember);
    }
    if party.members.len() >= MAX_PARTY_MEMBERS {
        return Err(PartyJoinError::Full);
    }
    let mut next = party.clone();
    next.invites.retain(|i| i.to_key != member.owner_key);
    next.members.push(member);
    Ok(next)
}

/// 退出する。リーダーが抜けたら解散（None）。
pub fn leave_party(party: &Party, owner_key: &str) -> Option<Party> {
    if party.leader_key == owner_key {
        return None;
    }
    let mut next = party.clone();
    next.members.retain(|m| m.owner_key != owner_key);
    Some(next)
}

/// 招待を出す（同じ相手への再送は時刻を更新する）。
pub fn add_invite(party: &Party, invite: PartyInvite) -> Party {
    let mut next = party.clone();
    next.invites.retain(|i| i.to_key != invite.to_key);
    next.invites.push(invite);
    next
}

/// 自分宛ての有効な招待。
pub fn invite_for<'a>(party: &'a Party, owner_key: &str, now: f64) -> Option<&'a PartyInvite> {
    let inv = party.invites.iter().find(|i| i.to_key == owner_key)?;
    if now - inv.at <= PARTY_INVITE_TTL_MS {
        Some(inv)
    } else {
        None
    }
}

fn finite_number(v: Option<&Value>) -> Option<f64> {
    v.and_then(|n| n.as_f64()).filter(|n| n.is_finite())
}

/// 保存値の検証つきパース。壊れていたら None。
pub fn parse_party(raw: &Value) -> Option<Party> {
    let data: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let obj = data.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    let leader_key = obj.get("leaderKey")?.as_str()?.to_string();
    let entrance = obj.get("entrance")?.as_object()?;
    let ex = finite_number(entrance.get("x"))?;
    let ey = finite_number(entrance.get("y"))?;
    let raw_members = obj.get("members")?.as_array()?;
    if raw_members.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    for m in raw_members {
        let mm = m.as_object()?;
        let owner_key = mm.get("ownerKey")?.as_str()?.to_string();
        let name = truncate_chars(mm.get("name")?.as_str()?, 40);
        let role = match mm.get("role").and_then(|r| r.as_str()) {
            Some(r) if is_adventure_role_id(r) => r.to_string(),
            Some(r) => r.to_string(),
            None => "free".to_string(),
        };
        let rank = match finite_number(mm.get("rank")) {
            Some(r) => (r.floor() as i64).clamp(1, 5),
            None => 1,
        };
        members.push(PartyMember {
            owner_key,
            name,
            role,
            rank,
        });
    }
    members.truncate(MAX_PARTY_MEMBERS);
    let mut invites = Vec::new();
    if let Some(raw_invites) = obj.get("invites").and_then(|i| i.as_array()) {
        for i in raw_invites {
            let Some(ii) = i.as_object() else { continue };
            let (Some(to_key), Some(at)) = (
                ii.get("toKey").and_then(|k| k.as_str()),
                finite_number(ii.get("at")),
            ) else {
                continue;
            };
            invites.push(PartyInvite {
                to_key: to_key.to_string(),
                name: ii
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| truncate_chars(n, 40))
                    .unwrap_or_default(),
                at,
            });
        }
    }
    Some(Party {
        id,
        leader_key,
        entrance: PartyEntrance { x: ex, y: ey },
        members,
        invites,
        created_at: finite_number(obj.get("createdAt")).unwrap_or(0.0),
    })
}

/// GET /api/worldbox/party の URL。ダンジョン内ではセッション要約も
/// 一緒に受け取るため space を付ける（原本 WorldBoxClient の取得形）。
pub fn party_get_url(dungeon_space: Option<&str>) -> String {
    match dungeon_space {
        Some(space) => format!("/api/worldbox/party?space={}", encode_uri_component(space)),
        None => "/api/worldbox/party".to_string(),
    }
}

/// POST /api/worldbox/party のボディ（原本 postParty の送信形:
/// action と現在位置 px/py を必ず含める）。
pub fn party_post_body(action: &str, px: f64, py: f64, extra: Value) -> Value {
    let mut body = json!({ "action": action, "px": px, "py": py });
    if let (Some(dst), Some(src)) = (body.as_object_mut(), extra.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    body
}

/// クライアント表示用ビュー（GET レスポンスの party 形）。
#[derive(Clone, PartialEq, Debug)]
pub struct PartyView {
    pub id: String,
    pub entrance: PartyEntrance,
    pub members: Vec<PartyMember>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PartyInviteView {
    pub party_id: String,
    pub leader_name: String,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct PartyResponse {
    pub party: Option<PartyView>,
    pub party_key: String,
    pub is_leader: bool,
    pub invite: Option<PartyInviteView>,
}

/// GET /api/worldbox/party のレスポンスをクライアント表示用に解釈する。
pub fn parse_party_response(raw: &Value) -> PartyResponse {
    let party = raw.get("party").and_then(|p| {
        let obj = p.as_object()?;
        let entrance = obj.get("entrance")?.as_object()?;
        let members = obj
            .get("members")?
            .as_array()?
            .iter()
            .filter_map(|m| {
                let mm = m.as_object()?;
                Some(PartyMember {
                    owner_key: String::new(),
                    name: mm.get("name")?.as_str()?.to_string(),
                    role: mm
                        .get("role")
                        .and_then(|r| r.as_str())
                        .unwrap_or("free")
                        .to_string(),
                    rank: finite_number(mm.get("rank")).map(|r| r as i64).unwrap_or(1),
                })
            })
            .collect::<Vec<_>>();
        Some(PartyView {
            id: obj.get("id")?.as_str()?.to_string(),
            entrance: PartyEntrance {
                x: finite_number(entrance.get("x"))?,
                y: finite_number(entrance.get("y"))?,
            },
            members,
        })
    });
    let invite = raw.get("invite").and_then(|i| {
        let obj = i.as_object()?;
        Some(PartyInviteView {
            party_id: obj.get("partyId")?.as_str()?.to_string(),
            leader_name: obj.get("leaderName")?.as_str()?.to_string(),
        })
    });
    PartyResponse {
        party,
        party_key: raw
            .get("partyKey")
            .and_then(|k| k.as_str())
            .unwrap_or("")
            .to_string(),
        is_leader: raw
            .get("isLeader")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        invite,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(key: &str) -> PartyMember {
        PartyMember {
            owner_key: key.into(),
            name: key.into(),
            role: "free".into(),
            rank: 1,
        }
    }

    fn sample_party() -> Party {
        create_party(
            "p1".into(),
            member("leader"),
            PartyEntrance { x: 3.0, y: 4.0 },
            100.0,
        )
    }

    #[test]
    fn id_and_key_rules() {
        // Node で評価した原本 makePartyId の形: p + base36(hash) + base36(now % 1296)。
        let id = make_party_id("user:1", 1_700_000_000_000);
        assert!(id.starts_with('p'));
        assert_eq!(id, make_party_id("user:1", 1_700_000_000_000));
        assert_ne!(id, make_party_id("user:2", 1_700_000_000_000));
        assert_eq!(party_key_of(None, "me"), "solo:me");
        assert_eq!(party_key_of(Some(&sample_party()), "me"), "p1");
    }

    #[test]
    fn join_leave_invite_rules() {
        let mut party = sample_party();
        party = add_invite(
            &party,
            PartyInvite {
                to_key: "a".into(),
                name: "a".into(),
                at: 1_000.0,
            },
        );
        assert!(invite_for(&party, "a", 1_000.0 + PARTY_INVITE_TTL_MS).is_some());
        assert!(invite_for(&party, "a", 1_000.0 + PARTY_INVITE_TTL_MS + 1.0).is_none());
        let joined = join_party(&party, member("a")).unwrap();
        assert_eq!(joined.members.len(), 2);
        assert!(joined.invites.is_empty());
        assert_eq!(
            join_party(&joined, member("a")),
            Err(PartyJoinError::AlreadyMember)
        );
        let mut full = joined.clone();
        full = join_party(&full, member("b")).unwrap();
        full = join_party(&full, member("c")).unwrap();
        assert_eq!(join_party(&full, member("d")), Err(PartyJoinError::Full));
        assert!(leave_party(&full, "leader").is_none());
        let left = leave_party(&full, "b").unwrap();
        assert_eq!(left.members.len(), 3);
    }

    #[test]
    fn parse_validation() {
        let raw = json!({
            "id": "p9", "leaderKey": "leader",
            "entrance": { "x": 1, "y": 2 },
            "members": [
                { "ownerKey": "leader", "name": "L", "role": "blade", "rank": 9 },
                { "ownerKey": "a", "name": "A" }
            ],
            "invites": [{ "toKey": "b", "at": 5 }],
            "createdAt": 7
        });
        let party = parse_party(&raw).unwrap();
        assert_eq!(party.members[0].rank, 5);
        assert_eq!(party.members[1].role, "free");
        assert_eq!(party.invites.len(), 1);
        let as_string = Value::String(raw.to_string());
        assert_eq!(parse_party(&as_string).unwrap().id, "p9");
        assert!(parse_party(&json!({ "id": "p", "leaderKey": "l" })).is_none());
        assert!(parse_party(
            &json!({ "id": "p", "leaderKey": "l", "entrance": { "x": 1, "y": 2 }, "members": [] })
        )
        .is_none());
    }

    #[test]
    fn api_shapes() {
        assert_eq!(party_get_url(None), "/api/worldbox/party");
        assert_eq!(
            party_get_url(Some("dungeon#x")),
            "/api/worldbox/party?space=dungeon%23x"
        );
        let body = party_post_body("invite", 1.5, 2.5, json!({ "targetId": "u2" }));
        assert_eq!(body["action"], "invite");
        assert_eq!(body["px"], 1.5);
        assert_eq!(body["targetId"], "u2");
        let resp = parse_party_response(&json!({
            "party": { "id": "p1", "entrance": { "x": 3, "y": 4 },
                       "members": [{ "name": "L", "role": "guard", "rank": 2 }] },
            "partyKey": "p1", "isLeader": true,
            "invite": { "partyId": "p2", "leaderName": "X" }
        }));
        assert_eq!(resp.party_key, "p1");
        assert!(resp.is_leader);
        assert_eq!(resp.party.unwrap().members[0].role, "guard");
        assert_eq!(resp.invite.unwrap().leader_name, "X");
    }
}
