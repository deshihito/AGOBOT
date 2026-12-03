//! コマンドカタログ（data/commands.json）の型と純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/catalog.ts
//! loadCatalog の fs 読み込みも含めて移植した。renderGuide（marked による
//! Markdown 描画）だけは対象外（描画エンジンの選定が別途必要なため）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandOption {
    pub name: String,
    #[serde(rename = "type")]
    pub option_type: String,
    pub required: bool,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub name: String,
    pub kind: String, // "slash" | "prefix"
    pub category: String,
    pub summary: String,
    pub usage: String,
    pub options: Vec<CommandOption>,
    pub permissions: Vec<String>,
    pub guild_only: bool,
    pub aliases: Vec<String>,
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub generated_at: String,
    pub categories: Vec<Category>,
    pub commands: Vec<Command>,
    #[serde(rename = "isSample")]
    pub is_sample: bool,
}

#[derive(Deserialize)]
struct RawCatalog {
    #[serde(default)]
    generated_at: Option<String>,
    #[serde(default)]
    categories: Option<Vec<Category>>,
    #[serde(default)]
    commands: Option<Vec<Command>>,
}

/// 公開一覧には一般公開しているスラッシュコマンドのみ表示する。
/// 原本: loadCatalog。data_dir は原本の `process.cwd()/data` に相当する場所。
/// commands.json があればそれを、無ければ commands.sample.json を読む。
/// 読み込み・パースに失敗した場合は Err（原本は例外を投げる）。
pub fn load_catalog(data_dir: &Path) -> Result<Catalog, String> {
    let real: PathBuf = data_dir.join("commands.json");
    let file = if real.exists() {
        real.clone()
    } else {
        data_dir.join("commands.sample.json")
    };
    let is_sample = file != real;
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("カタログを読み込めませんでした: {e}"))?;
    let raw: RawCatalog =
        serde_json::from_str(&text).map_err(|e| format!("カタログの形式が不正です: {e}"))?;
    let commands = raw
        .commands
        .unwrap_or_default()
        .into_iter()
        .filter(|c| {
            !c.hidden
                && c.kind == "slash"
                && !c
                    .name
                    .split(' ')
                    .any(|part| part == "nation" || part.starts_with("nation_"))
        })
        .collect();
    Ok(Catalog {
        generated_at: raw.generated_at.unwrap_or_default(),
        categories: raw.categories.unwrap_or_default(),
        commands,
        is_sample,
    })
}

/// 原本: commandId。`{kind}-{name}` の空白列を "-" に畳む。
pub fn command_id(command: &Command) -> String {
    let raw = format!("{}-{}", command.kind, command.name);
    let mut out = String::with_capacity(raw.len());
    let mut in_ws = false;
    for c in raw.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push('-');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// 原本: displayName。
pub fn display_name(command: &Command) -> String {
    if command.kind == "slash" {
        format!("/{}", command.name)
    } else {
        format!("!{}", command.name)
    }
}

const PERMISSION_LABELS: &[(&str, &str)] = &[
    ("administrator", "管理者"),
    ("manage_guild", "サーバー管理"),
    ("manage_messages", "メッセージの管理"),
    ("manage_channels", "チャンネルの管理"),
    ("manage_roles", "ロールの管理"),
];

/// 原本: permissionLabel（対応が無ければ名前そのまま）。
pub fn permission_label(name: &str) -> &str {
    PERMISSION_LABELS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, label)| *label)
        .unwrap_or(name)
}

/// ルールページに出すゲーム：game カテゴリで guide があるコマンド。
/// 原本: games。
pub fn games(catalog: &Catalog) -> Vec<&Command> {
    catalog
        .commands
        .iter()
        .filter(|c| c.category == "game" && c.guide.as_deref().is_some_and(|g| !g.is_empty()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, kind: &str) -> Command {
        Command {
            name: name.to_string(),
            kind: kind.to_string(),
            category: "game".to_string(),
            summary: String::new(),
            usage: String::new(),
            options: Vec::new(),
            permissions: Vec::new(),
            guild_only: false,
            aliases: Vec::new(),
            hidden: false,
            guide: None,
        }
    }

    #[test]
    fn ids_and_names() {
        let c = command("jinrou start", "slash");
        assert_eq!(command_id(&c), "slash-jinrou-start");
        assert_eq!(display_name(&c), "/jinrou start");
        let p = command("dice", "prefix");
        assert_eq!(display_name(&p), "!dice");
        assert_eq!(command_id(&p), "prefix-dice");
    }

    #[test]
    fn permission_labels() {
        assert_eq!(permission_label("administrator"), "管理者");
        assert_eq!(permission_label("manage_roles"), "ロールの管理");
        assert_eq!(permission_label("unknown_perm"), "unknown_perm");
    }

    #[test]
    fn load_catalog_filters() {
        let dir = std::env::temp_dir().join(format!("agobot-catalog-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sample = serde_json::json!({
            "generated_at": "2026-12-01T00:00:00Z",
            "categories": [{ "id": "game", "label": "ゲーム", "description": "d" }],
            "commands": [
                { "name": "jinrou", "kind": "slash", "category": "game", "summary": "s", "usage": "u",
                  "options": [], "permissions": [], "guild_only": true, "aliases": [], "hidden": false, "guide": "g" },
                { "name": "secret", "kind": "slash", "category": "game", "summary": "s", "usage": "u",
                  "options": [], "permissions": [], "guild_only": false, "aliases": [], "hidden": true },
                { "name": "dice", "kind": "prefix", "category": "game", "summary": "s", "usage": "u",
                  "options": [], "permissions": [], "guild_only": false, "aliases": [], "hidden": false },
                { "name": "nation create", "kind": "slash", "category": "worldbox", "summary": "s", "usage": "u",
                  "options": [], "permissions": [], "guild_only": true, "aliases": [], "hidden": false }
            ]
        });
        std::fs::write(
            dir.join("commands.sample.json"),
            serde_json::to_string(&sample).unwrap(),
        )
        .unwrap();
        let catalog = load_catalog(&dir).unwrap();
        assert!(catalog.is_sample);
        assert_eq!(catalog.commands.len(), 1);
        assert_eq!(catalog.commands[0].name, "jinrou");
        assert_eq!(games(&catalog).len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
