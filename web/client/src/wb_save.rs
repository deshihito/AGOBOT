//! プレイヤーセーブ変換と保存先選択（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/save.ts + save-source.ts。
//! v6: セーブは { version: 6, space, x, y, worldReturn }。v5 以前は破棄する。
//! サーバー側移植（web/src/weblib/worldbox/g1/save.rs）と同じ規則。

use serde_json::{json, Value};

use crate::wb_mapgen::WORLD_COORD_LIMIT;

/// セーブ形式のバージョン。
pub const SAVE_VERSION: i64 = 6;
/// localStorage のキー。
pub const SAVE_KEY: &str = "ago-worldbox-save-v6";

// 空間寸法（原本 save.ts が直書きする値）。
const LOBBY_W: f64 = 224.0;
const LOBBY_H: f64 = 136.0;
const LOBBY2_W: f64 = 40.0;
const LOBBY2_H: f64 = 28.0;
const LOBBY3_W: f64 = 32.0;
const LOBBY3_H: f64 = 24.0;
const TENT_MAX_W: f64 = 22.0;
const TENT_MAX_H: f64 = 17.0;

/// 座標。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos {
    pub x: f64,
    pub y: f64,
}

/// プレイヤー状態（位置と空間）。座標はタイル単位の浮動小数。
#[derive(Debug, Clone, PartialEq)]
pub struct WorldBoxState {
    pub space: String,
    pub x: f64,
    pub y: f64,
    /// ロビーから戻る先のワールド位置。ロビー未訪問なら None。
    pub world_return: Option<Pos>,
}

fn clamp_pos(v: f64, max: f64) -> f64 {
    v.max(0.5).min(max - 0.5)
}

/// インスタンス空間 ID（"cave:x,y:層" 等）の種別を返す。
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

fn parse_instance_rest(rest: &str) -> bool {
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

fn sanitize_space(raw: Option<&Value>) -> String {
    match raw.and_then(|v| v.as_str()) {
        Some(s @ ("lobby" | "lobby2" | "lobby3" | "tent")) => s.to_string(),
        Some(s) if instance_kind_of(s).is_some() => s.to_string(),
        _ => "world".to_string(),
    }
}

/// 空間に合わせて座標を丸める。
pub fn clamp_to_space(space: &str, x: f64, y: f64) -> Pos {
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
    let lim = |v: f64| v.clamp(-(WORLD_COORD_LIMIT as f64), WORLD_COORD_LIMIT as f64);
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

/// 状態 → セーブ JSON 文字列（serializeSave）。
pub fn serialize_save(state: &WorldBoxState) -> String {
    let pos = clamp_to_space(&state.space, state.x, state.y);
    let world_return = state
        .world_return
        .map(|p| clamp_to_space("world", p.x, p.y));
    json!({
        "version": SAVE_VERSION,
        "space": state.space,
        "x": pos.x,
        "y": pos.y,
        "worldReturn": world_return.map(|p| json!({ "x": p.x, "y": p.y })),
    })
    .to_string()
}

/// セーブ JSON 文字列 → 状態。壊れている・v6 でない場合は None。
pub fn parse_save(json_str: Option<&str>) -> Option<WorldBoxState> {
    let text = json_str?;
    let data: Value = serde_json::from_str(text).ok()?;
    if data.get("version").and_then(|v| v.as_i64()) != Some(SAVE_VERSION) {
        return None;
    }
    let x = data.get("x").and_then(|v| v.as_f64())?;
    let y = data.get("y").and_then(|v| v.as_f64())?;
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

/// 初期セーブの選択結果。
#[derive(Debug, Clone, PartialEq)]
pub struct InitialSaveChoice {
    /// 採用する状態。新規プレイヤーなら None。
    pub state: Option<WorldBoxState>,
    /// "online" | "local" | "new"
    pub source: &'static str,
    /// ローカルを採用した場合にオンラインへ移行保存すべきか。
    pub push_local_to_online: bool,
}

/// ログイン中はサーバーのセーブを正とし、サーバーに無くてローカルに
/// ある場合はローカルを採用してオンラインへ移行保存する。
pub fn choose_initial_save(
    online: Option<WorldBoxState>,
    local: Option<WorldBoxState>,
    logged_in: bool,
) -> InitialSaveChoice {
    if logged_in {
        if let Some(state) = online {
            return InitialSaveChoice {
                state: Some(state),
                source: "online",
                push_local_to_online: false,
            };
        }
    }
    if let Some(state) = local {
        return InitialSaveChoice {
            state: Some(state),
            source: "local",
            push_local_to_online: logged_in,
        };
    }
    InitialSaveChoice {
        state: None,
        source: "new",
        push_local_to_online: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrip() {
        let st = WorldBoxState {
            space: "world".into(),
            x: 12.5,
            y: -3.25,
            world_return: Some(Pos { x: 1.0, y: 2.0 }),
        };
        let text = serialize_save(&st);
        let back = parse_save(Some(&text)).expect("parse");
        assert_eq!(back, st);
    }

    #[test]
    fn parse_rejects_old_versions_and_garbage() {
        assert!(parse_save(Some(r#"{"version":5,"x":1,"y":2}"#)).is_none());
        assert!(parse_save(Some("not json")).is_none());
        assert!(parse_save(None).is_none());
        assert!(parse_save(Some(r#"{"version":6,"x":"a","y":2}"#)).is_none());
    }

    #[test]
    fn parse_clamps_to_space() {
        let st =
            parse_save(Some(r#"{"version":6,"space":"lobby","x":9999,"y":-5}"#)).expect("parse");
        assert_eq!(st.space, "lobby");
        assert_eq!(st.x, LOBBY_W - 0.5);
        assert_eq!(st.y, 0.5);
        let st = parse_save(Some(r#"{"version":6,"space":"???","x":1,"y":2}"#)).expect("parse");
        assert_eq!(st.space, "world");
    }

    #[test]
    fn choose_initial_save_rules() {
        let online = WorldBoxState {
            space: "world".into(),
            x: 1.0,
            y: 1.0,
            world_return: None,
        };
        let local = WorldBoxState {
            space: "world".into(),
            x: 2.0,
            y: 2.0,
            world_return: None,
        };
        let c = choose_initial_save(Some(online.clone()), Some(local.clone()), true);
        assert_eq!(c.source, "online");
        let c = choose_initial_save(None, Some(local.clone()), true);
        assert_eq!(c.source, "local");
        assert!(c.push_local_to_online);
        let c = choose_initial_save(Some(online), Some(local.clone()), false);
        assert_eq!(c.source, "local");
        assert!(!c.push_local_to_online);
        let c = choose_initial_save(None, None, true);
        assert_eq!(c.source, "new");
        assert!(c.state.is_none());
    }
}
