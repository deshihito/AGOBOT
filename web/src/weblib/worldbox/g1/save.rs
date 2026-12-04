//! 原本 web/lib/worldbox/save.ts の移植（プレイヤーセーブ変換・純粋ロジック）。
//!
//! v6: セーブは { version: 6, space, x, y, worldReturn }。v5 以前は破棄する。

use serde_json::{json, Value};

use super::mapgen::WORLD_COORD_LIMIT;

pub const SAVE_VERSION: i64 = 6;

// 空間寸法（原本 save.ts が直書きする値。lobby.ts / lobby-floors.ts /
// tent.ts の正と一致させる）。
const LOBBY_W: f64 = 224.0;
const LOBBY_H: f64 = 136.0;
const LOBBY2_W: f64 = 40.0;
const LOBBY2_H: f64 = 28.0;
const LOBBY3_W: f64 = 32.0;
const LOBBY3_H: f64 = 24.0;
const TENT_MAX_W: f64 = 22.0;
const TENT_MAX_H: f64 = 17.0;

/// プレイヤー状態（位置と空間）。座標はタイル単位の浮動小数。
#[derive(Debug, Clone, PartialEq)]
pub struct WorldBoxState {
    pub space: String,
    pub x: f64,
    pub y: f64,
    /// ロビーから戻る先のワールド位置。ロビー未訪問なら None。
    pub world_return: Option<Pos>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos {
    pub x: f64,
    pub y: f64,
}

fn clamp_pos(v: f64, max: f64) -> f64 {
    v.max(0.5).min(max - 0.5)
}

/// インスタンス空間 ID（"cave:x,y:層" 等）の種別を返す。
/// 原本の正規表現 /^(cave|ruins|dungeon):(-?\d+),(-?\d+):(\d+)$/ と等価。
pub fn instance_kind_of(space: &str) -> Option<&str> {
    for kind in ["cave", "ruins", "dungeon"] {
        if let Some(rest) = space.strip_prefix(kind).and_then(|r| r.strip_prefix(':')) {
            if parse_instance_rest(rest) {
                return Some(kind);
            }
        }
    }
    None
}

/// "(-?\d+),(-?\d+):(\d+)" の形かどうか。
pub fn parse_instance_rest(rest: &str) -> bool {
    fn take_int(s: &str, signed: bool) -> Option<&str> {
        let s = if signed {
            s.strip_prefix('-').unwrap_or(s)
        } else {
            s
        };
        let digits: usize = s.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        Some(&s[digits..])
    }
    let Some(rest) = take_int(rest, true) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(',') else {
        return false;
    };
    let Some(rest) = take_int(rest, true) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(':') else {
        return false;
    };
    take_int(rest, false).is_some_and(|r| r.is_empty())
}

/// インスタンス空間 ID の形かどうか（presence.ts の正規表現と同じ）。
pub fn is_instance_space(space: &str) -> bool {
    instance_kind_of(space).is_some()
}

fn sanitize_space(raw: Option<&Value>) -> String {
    match raw.and_then(|v| v.as_str()) {
        Some(s @ ("lobby" | "lobby2" | "lobby3" | "tent")) => s.to_string(),
        Some(s) if instance_kind_of(s).is_some() => s.to_string(),
        _ => "world".to_string(),
    }
}

/// 空間に合わせて座標を丸める。
fn clamp_to_space(space: &str, x: f64, y: f64) -> Pos {
    let kind = instance_kind_of(space);
    let dims = match space {
        "lobby" => Some((LOBBY_W, LOBBY_H)),
        "lobby2" => Some((LOBBY2_W, LOBBY2_H)),
        "lobby3" => Some((LOBBY3_W, LOBBY3_H)),
        "tent" => Some((TENT_MAX_W, TENT_MAX_H)),
        _ => match kind {
            Some("cave") => Some((64.0, 64.0)),
            Some("ruins") => Some((48.0, 48.0)),
            Some("dungeon") => Some((52.0, 52.0)),
            _ => None,
        },
    };
    if let Some((w, h)) = dims {
        return Pos {
            x: clamp_pos(x, w),
            y: clamp_pos(y, h),
        };
    }
    let lim = |v: f64| v.clamp(-WORLD_COORD_LIMIT, WORLD_COORD_LIMIT);
    Pos {
        x: lim(x),
        y: lim(y),
    }
}

fn parse_world_return(raw: Option<&Value>) -> Option<Pos> {
    let v = raw?;
    let x = v.get("x")?.as_f64()?;
    let y = v.get("y")?.as_f64()?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(clamp_to_space("world", x, y))
}

/// 原本 serializeSave。tp_at は正の有限値のときだけ付ける。
pub fn serialize_save(state: &WorldBoxState, tp_at: Option<i64>) -> String {
    let pos = clamp_to_space(&state.space, state.x, state.y);
    let world_return = state
        .world_return
        .map(|p| clamp_to_space("world", p.x, p.y));
    let mut value = json!({
        "version": SAVE_VERSION,
        "space": state.space,
        "x": pos.x,
        "y": pos.y,
        "worldReturn": world_return.map(|p| json!({ "x": p.x, "y": p.y })),
    });
    if let Some(tp) = tp_at.filter(|t| *t > 0) {
        value
            .as_object_mut()
            .unwrap()
            .insert("tpAt".to_string(), json!(tp));
    }
    value.to_string()
}

/// 原本 parseSaveTpAt。解釈できない場合は 0。
pub fn parse_save_tp_at(json_text: Option<&str>) -> i64 {
    let Some(text) = json_text else { return 0 };
    let Ok(data) = serde_json::from_str::<Value>(text) else {
        return 0;
    };
    match data.get("tpAt").and_then(|v| v.as_f64()) {
        Some(v) if v.is_finite() && v > 0.0 => v as i64,
        _ => 0,
    }
}

/// 原本 parseSave。壊れている・v6 でない場合は None。
pub fn parse_save(json_text: Option<&str>) -> Option<WorldBoxState> {
    let text = json_text?;
    let data: Value = serde_json::from_str(text).ok()?;
    if data.get("version").and_then(|v| v.as_f64()) != Some(SAVE_VERSION as f64) {
        return None;
    }
    let x = data.get("x")?.as_f64()?;
    let y = data.get("y")?.as_f64()?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let space = sanitize_space(data.get("space"));
    let pos = clamp_to_space(&space, x, y);
    Some(WorldBoxState {
        space,
        x: pos.x,
        y: pos.y,
        world_return: parse_world_return(data.get("worldReturn")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_version_gate() {
        let state = WorldBoxState {
            space: "world".to_string(),
            x: 10.5,
            y: -3.5,
            world_return: None,
        };
        let text = serialize_save(&state, None);
        assert_eq!(parse_save(Some(&text)), Some(state));
        // v5 は破棄する。
        assert_eq!(parse_save(Some(r#"{"version":5,"x":1,"y":2}"#)), None);
        assert_eq!(parse_save(Some("not json")), None);
        assert_eq!(parse_save(None), None);
    }

    #[test]
    fn clamps_to_lobby_and_reads_tp_at() {
        let parsed = parse_save(Some(
            r#"{"version":6,"space":"lobby","x":9999,"y":-5,"worldReturn":null,"tpAt":123}"#,
        ))
        .unwrap();
        assert_eq!(parsed.x, LOBBY_W - 0.5);
        assert_eq!(parsed.y, 0.5);
        let text = r#"{"version":6,"space":"world","x":1,"y":1,"tpAt":456}"#;
        assert_eq!(parse_save_tp_at(Some(text)), 456);
        assert_eq!(parse_save_tp_at(Some("{}")), 0);
    }

    #[test]
    fn instance_space_detection() {
        assert_eq!(instance_kind_of("cave:-3,10:2"), Some("cave"));
        assert_eq!(instance_kind_of("dungeon:0,0:12"), Some("dungeon"));
        assert_eq!(instance_kind_of("cave:1,2"), None);
        assert_eq!(instance_kind_of("world"), None);
    }
}
