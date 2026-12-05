//! 国データの解釈（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/nations.ts の NationsResponse /
//! NationView。首都マーカー・ネームプレートの国色・「国へ移動」の可否に使う。

use std::collections::HashMap;

use serde_json::Value;

/// 国の表示情報。
#[derive(Debug, Clone, PartialEq)]
pub struct NationView {
    pub id: String,
    pub name: String,
    pub color: String,
    pub capital: (i64, i64),
    pub members: i64,
    /// 繁栄度（国民数から算出する所属指標）。
    pub prosperity: i64,
}

/// 自分の所属（me）。
#[derive(Debug, Clone, PartialEq)]
pub struct NationMe {
    pub nation_id: String,
    pub role: String,
}

/// 自分が参加しているサーバー1件分（建国・参加の入口）。
#[derive(Debug, Clone, PartialEq)]
pub struct MyGuildView {
    pub guild_id: String,
    pub name: String,
    pub owner: bool,
    pub has_nation: bool,
    pub my_role: String,
    pub entry_fee: i64,
}

/// GET /api/worldbox/nations の解釈結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NationsState {
    pub nations: Vec<NationView>,
    /// 自分が所属しているか（me !== null）。
    pub me_present: bool,
    /// 自分の所属の詳細（nationId / role）。
    pub me: Option<NationMe>,
    /// ログイン中か。
    pub logged_in: bool,
    /// ログイン中ユーザーの参加サーバー（建国・参加の候補）。
    pub my_guilds: Vec<MyGuildView>,
    /// サーバー一覧の取得に再ログインが必要か。
    pub guilds_scope_required: bool,
    /// presenceId → 国の色（ネームプレートの枠色）。
    pub player_colors: HashMap<String, String>,
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(|x| x.as_str()).map(|s| s.to_string())
}

pub fn parse_nations(raw: &Value) -> NationsState {
    let me = raw.get("me").filter(|m| !m.is_null()).map(|m| NationMe {
        nation_id: text(m.get("nationId"))
            .or_else(|| text(m.get("guildId")))
            .unwrap_or_default(),
        role: text(m.get("role")).unwrap_or_else(|| "citizen".to_string()),
    });
    let mut state = NationsState {
        me_present: me.is_some(),
        me,
        logged_in: raw
            .get("loggedIn")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        guilds_scope_required: raw
            .get("guildsScopeRequired")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        ..Default::default()
    };
    if let Some(list) = raw.get("nations").and_then(|v| v.as_array()) {
        for n in list {
            let capital = n.get("capital");
            let cx = capital.and_then(|c| c.get("x")).and_then(|v| v.as_i64());
            let cy = capital.and_then(|c| c.get("y")).and_then(|v| v.as_i64());
            if let (Some(id), Some(color), Some(x), Some(y)) = (
                text(n.get("id")).or_else(|| text(n.get("guildId"))),
                text(n.get("color")),
                cx,
                cy,
            ) {
                state.nations.push(NationView {
                    id,
                    name: text(n.get("name")).unwrap_or_default(),
                    color,
                    capital: (x, y),
                    members: n.get("members").and_then(|v| v.as_i64()).unwrap_or(0),
                    prosperity: n.get("prosperity").and_then(|v| v.as_i64()).unwrap_or(0),
                });
            }
        }
    }
    if let Some(list) = raw.get("myGuilds").and_then(|v| v.as_array()) {
        for g in list {
            let Some(guild_id) = text(g.get("guildId")) else {
                continue;
            };
            state.my_guilds.push(MyGuildView {
                guild_id,
                name: text(g.get("name")).unwrap_or_default(),
                owner: g.get("owner").and_then(|v| v.as_bool()).unwrap_or(false),
                has_nation: g
                    .get("hasNation")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                my_role: text(g.get("myRole")).unwrap_or_else(|| "citizen".to_string()),
                entry_fee: g.get("entryFee").and_then(|v| v.as_i64()).unwrap_or(0),
            });
        }
    }
    if let Some(map) = raw.get("playerNations").and_then(|v| v.as_object()) {
        for (pid, nv) in map {
            // playerNations の値は NationView 相当、または色文字列そのもの。
            let color = text(Some(nv)).or_else(|| text(nv.get("color")));
            if let Some(color) = color {
                state.player_colors.insert(pid.clone(), color);
            }
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_views_and_colors() {
        let state = parse_nations(&json!({
            "nations": [
                { "id": "g1", "guildId": "g1", "name": "アゴ国", "color": "#e5484d",
                  "capital": { "x": 100, "y": -50 }, "members": 3, "prosperity": 10,
                  "kingId": "u1", "createdAt": 1 }
            ],
            "warMarks": {},
            "me": { "guildId": "g1" },
            "playerNations": { "p1": { "color": "#e5484d" }, "p2": "#0091ff" },
            "loggedIn": true,
            "myGuilds": [],
            "guildsScopeRequired": false
        }));
        assert!(state.me_present);
        assert_eq!(state.nations.len(), 1);
        assert_eq!(state.nations[0].capital, (100, -50));
        assert_eq!(state.nations[0].prosperity, 10);
        assert!(state.logged_in);
        assert_eq!(state.me.as_ref().unwrap().nation_id, "g1");
        assert_eq!(
            state.player_colors.get("p1").map(|s| s.as_str()),
            Some("#e5484d")
        );
        assert_eq!(
            state.player_colors.get("p2").map(|s| s.as_str()),
            Some("#0091ff")
        );
    }

    #[test]
    fn empty_response() {
        let state = parse_nations(&json!({
            "nations": [], "warMarks": {}, "me": null, "playerNations": {},
            "loggedIn": false, "myGuilds": [], "guildsScopeRequired": false
        }));
        assert!(!state.me_present);
        assert!(state.nations.is_empty());
    }
}
