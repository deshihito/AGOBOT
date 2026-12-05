//! ショートカット管理配線（原本: src/core/general/shortcuts.py +
//! src/core/general/shortcut_settings.py）。
//!
//! 設定は guild_settings の raw セクション "message_shortcuts"
//! （{"items": [行, ...]}）に Python 版と同形式で保存する。
//! 行の変換（Json ⇄ ShortcutItem）と純粋操作（add / update / remove /
//! matching）はロジック側（shortcut_settings.rs）を使い、ここでは
//! ストア読み書き・管理パネル・メッセージ実行フックを担う。
//!
//! 実行の委譲先は quick と同じ dispatch 群（general は panel の
//! dispatch、vc は VC dispatch 等）で、いずれも配線層に未公開のため
//! 実行本体は TODO（統合時に quick の dispatch_delegated と共通化する）。
//! ガード判定（所有者・公開反転ブロック・MIQ トリガー除外）は実装済み。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use super::econ::{now_epoch, wait_owner_action};
use super::quick::default_registry_specs;
use crate::features::{Context, Data, Error};
use crate::logic::general::miq::is_miq_trigger;
use crate::logic::general::quick::ParamValue;
use crate::logic::general::shortcut_settings::{
    add, matching, remove, update, ShortcutAction, ShortcutItem, SECTION,
};
use crate::logic::general::shortcuts::{can_execute_via_message, manager_description};
use crate::logic::support::common::Json;

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);

// ---------------------------------------------------------------------------
// Json ⇄ ShortcutItem 変換（Python 版 _all の掃除相当: dict 以外・壊れた
// 行は落とす）
// ---------------------------------------------------------------------------

fn param_from_json(value: &Json) -> Option<ParamValue> {
    match value {
        Json::Bool(b) => Some(ParamValue::Bool(*b)),
        Json::Int(v) => Some(ParamValue::Int(*v)),
        Json::Num(v) => Some(ParamValue::Number(*v)),
        Json::Str(s) => Some(ParamValue::Text(s.clone())),
        _ => None,
    }
}

fn param_to_json(value: &ParamValue) -> Json {
    match value {
        ParamValue::Bool(b) => Json::Bool(*b),
        ParamValue::Int(v) => Json::Int(*v),
        ParamValue::Number(v) => Json::Num(*v),
        ParamValue::Text(s) => Json::Str(s.clone()),
    }
}

fn params_from_json(value: Option<&Json>) -> Vec<(String, ParamValue)> {
    match value {
        Some(Json::Obj(pairs)) => pairs
            .iter()
            .filter_map(|(key, value)| param_from_json(value).map(|v| (key.clone(), v)))
            .collect(),
        _ => Vec::new(),
    }
}

fn item_from_json(value: &Json) -> Option<ShortcutItem> {
    let Json::Obj(_) = value else { return None };
    let id = match value.get("id") {
        Some(Json::Str(s)) => s.clone(),
        _ => return None,
    };
    let user_id = match value.get("user_id") {
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => *v as i64,
        _ => return None,
    };
    let trigger = match value.get("trigger") {
        Some(Json::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let action_json = value.get("action");
    let text_field = |key: &str| match action_json.and_then(|a| a.get(key)) {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    };
    let action = ShortcutAction {
        root: text_field("root"),
        genre: text_field("genre"),
        value: text_field("value"),
        options: params_from_json(action_json.and_then(|a| a.get("options"))),
    };
    let params = match value.get("params") {
        Some(Json::Obj(_)) => Some(params_from_json(value.get("params"))),
        _ => None,
    };
    Some(ShortcutItem {
        id,
        user_id,
        trigger,
        action,
        params,
    })
}

fn item_to_json(item: &ShortcutItem) -> Json {
    let mut action_pairs: Vec<(String, Json)> = Vec::new();
    if let Some(root) = &item.action.root {
        action_pairs.push(("root".to_string(), Json::Str(root.clone())));
    }
    if let Some(genre) = &item.action.genre {
        action_pairs.push(("genre".to_string(), Json::Str(genre.clone())));
    }
    if let Some(value) = &item.action.value {
        action_pairs.push(("value".to_string(), Json::Str(value.clone())));
    }
    if !item.action.options.is_empty() {
        action_pairs.push((
            "options".to_string(),
            Json::Obj(
                item.action
                    .options
                    .iter()
                    .map(|(k, v)| (k.clone(), param_to_json(v)))
                    .collect(),
            ),
        ));
    }
    let mut pairs = vec![
        ("id".to_string(), Json::Str(item.id.clone())),
        ("user_id".to_string(), Json::Int(item.user_id)),
        ("trigger".to_string(), Json::Str(item.trigger.clone())),
        ("action".to_string(), Json::Obj(action_pairs)),
    ];
    if let Some(params) = &item.params {
        pairs.push((
            "params".to_string(),
            Json::Obj(
                params
                    .iter()
                    .map(|(k, v)| (k.clone(), param_to_json(v)))
                    .collect(),
            ),
        ));
    }
    Json::Obj(pairs)
}

/// ストアから全行を読む。
pub fn load_rows(data: &Data, guild_id: i64) -> Vec<ShortcutItem> {
    data.guild_settings.ensure_loaded(now_epoch());
    let section = data.guild_settings.get_raw_section(guild_id, SECTION);
    match section.get("items") {
        Some(Json::Arr(items)) => items.iter().filter_map(item_from_json).collect(),
        _ => Vec::new(),
    }
}

/// 全行をストアへ保存する。
pub fn save_rows(data: &Data, guild_id: i64, rows: &[ShortcutItem]) {
    let items = Json::Arr(rows.iter().map(item_to_json).collect());
    data.guild_settings.update_raw_section(
        guild_id,
        SECTION,
        &[("items".to_string(), Some(items))],
        now_epoch(),
    );
}

// ---------------------------------------------------------------------------
// 管理パネル（dispatch 値: "shortcut_manage"）
// ---------------------------------------------------------------------------

fn manager_embed(items: &[ShortcutItem], notice: Option<&str>) -> CreateEmbed {
    CreateEmbed::new()
        .title("ショートカット管理")
        .description(manager_description(items, notice))
        .color(0xFFFFFF)
}

fn manager_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("shortcut:refresh")
            .label("一覧更新")
            .style(ButtonStyle::Secondary),
        CreateButton::new("shortcut:close")
            .label("閉じる")
            .style(ButtonStyle::Secondary),
    ])]
}

fn delete_components(items: &[ShortcutItem]) -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = if items.is_empty() {
        vec![CreateSelectMenuOption::new(
            "登録されていません",
            "__none__",
        )]
    } else {
        items
            .iter()
            .map(|item| CreateSelectMenuOption::new(item.trigger.clone(), item.id.clone()))
            .collect()
    };
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "shortcut:delete_pick",
                CreateSelectMenuKind::String { options },
            )
            .placeholder("削除するショートカットを選択"),
        ),
        CreateActionRow::Buttons(vec![CreateButton::new("shortcut:back")
            .label("戻る")
            .style(ButtonStyle::Secondary)]),
    ]
}

/// /general パネルからの入口（dispatch 値: "shortcut_manage"）。
///
/// 登録・編集フロー（パネルでアクションを選んで登録する導線）は各
/// パネル側の「ショートカットに登録」ボタンが入口で、panel.rs の
/// dispatch 未接続のため TODO。ここでは一覧表示と削除を行う。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0) as i64;
    let mine = crate::logic::general::shortcut_settings::for_user(
        &load_rows(data, guild_id),
        owner as i64,
    );
    let mut initial_components = manager_components();
    if !mine.is_empty() {
        initial_components.extend(delete_components(&mine));
    }
    let mut notice: Option<String> = None;
    // Python 版 ShortcutManagerView は as_panel_v2 経由（Components V2）。
    let message = match crate::shared::cv2::respond_message(
        &http.http,
        interaction,
        &crate::shared::cv2::panel_data(&manager_embed(&mine, None), &initial_components),
        true,
    )
    .await
    {
        Ok(()) => interaction.get_response(http).await?,
        Err(error) => return Err(Box::new(error)),
    };
    let shard = http.shard.clone();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            let rows = crate::logic::general::shortcut_settings::for_user(
                &load_rows(data, guild_id),
                owner as i64,
            );
            let mut components = manager_components();
            if !rows.is_empty() {
                components.extend(delete_components(&rows));
            }
            super::econ::disable_panel_v2(http, &message, &manager_embed(&rows, None), &components)
                .await;
            return Ok(());
        };
        let mut rows_now = crate::logic::general::shortcut_settings::for_user(
            &load_rows(data, guild_id),
            owner as i64,
        );
        match action.data.custom_id.as_str() {
            "shortcut:close" => {
                let mut components = manager_components();
                if !rows_now.is_empty() {
                    components.extend(delete_components(&rows_now));
                }
                super::econ::disable_panel_v2(
                    http,
                    &message,
                    &manager_embed(&rows_now, None),
                    &components,
                )
                .await;
                return Ok(());
            }
            "shortcut:refresh" => {
                notice = None;
            }
            "shortcut:back" => {}
            "shortcut:delete_pick" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &action.data.kind
                {
                    if let Some(item_id) = values.first() {
                        if item_id != "__none__" {
                            let all = load_rows(data, guild_id);
                            let (next, removed) = remove(&all, owner as i64, item_id);
                            if removed {
                                save_rows(data, guild_id, &next);
                                notice = Some("削除しました。".to_string());
                                rows_now = crate::logic::general::shortcut_settings::for_user(
                                    &next,
                                    owner as i64,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        // 削除セレクトは、一覧が1件以上あれば常時2段目として出す形に
        // 簡略化している（Python 版はボタンでモード切替）。
        let mut components = manager_components();
        if !rows_now.is_empty() {
            components.extend(delete_components(&rows_now));
        }
        crate::shared::cv2::respond_update(
            &http.http,
            &action,
            &crate::shared::cv2::panel_edit_data(
                &manager_embed(&rows_now, notice.as_deref()),
                &components,
            ),
        )
        .await?;
        notice = None;
    }
}

// ---------------------------------------------------------------------------
// メッセージ実行フック
// ---------------------------------------------------------------------------

/// メッセージでのトリガー実行フック（原本 ShortcutsMixin.execute_shortcut
/// の入口判定）。main.rs の Message フックから呼ぶ想定。
///
/// 一致するショートカットがあっても実行委譲先（dispatch 群）が
/// 未接続のため、現状は実行せず false を返す（TODO: 統合時に
/// quick の dispatch_delegated と共通の委譲へ差し替える）。
/// MIQ トリガーではどのショートカットも実行しない（原本どおり）。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) -> bool {
    if msg.author.bot {
        return false;
    }
    let Some(guild_id) = msg.guild_id else {
        return false;
    };
    let bot_id = ctx.cache.current_user().id.get();
    if is_miq_trigger(
        &msg.content,
        msg.message_reference.is_some(),
        Some(bot_id as i64),
    ) {
        return false;
    }
    let rows = load_rows(data, guild_id.get() as i64);
    let author_id = msg.author.id.get() as i64;
    let hits = matching(&rows, msg.content.trim(), Some(author_id));
    let Some(item) = hits.into_iter().next() else {
        return false;
    };
    if !can_execute_via_message(&item, author_id) {
        return false;
    }
    // TODO: 実行委譲（root ごとの dispatch）。委譲先が公開されたら
    // ここで effective_params(item) と shortcut_vc_params を使って実行し、
    // 成功で true を返す。
    tracing::debug!(
        "shortcut matched but dispatch not wired yet: trigger={} user={}",
        item.trigger,
        author_id
    );
    false
}

/// 登録ヘルパー（他パネルの「ショートカットに登録」導線・テスト用）。
/// ロジック側 add をストア読み書きで包む。
pub fn register_shortcut(
    data: &Data,
    guild_id: i64,
    user_id: i64,
    trigger: &str,
    action: ShortcutAction,
    params: Option<Vec<(String, ParamValue)>>,
) -> Result<ShortcutItem, String> {
    let rows = load_rows(data, guild_id);
    let registry = default_registry_specs();
    let (next, item) = add(&rows, user_id, trigger, action, params, &registry)?;
    save_rows(data, guild_id, &next);
    Ok(item)
}

/// 更新ヘルパー（ロジック側 update をストア読み書きで包む）。
pub fn update_shortcut(
    data: &Data,
    guild_id: i64,
    user_id: i64,
    item_id: &str,
    trigger: Option<&str>,
    action: Option<ShortcutAction>,
    params: Option<Vec<(String, ParamValue)>>,
) -> Result<ShortcutItem, String> {
    let rows = load_rows(data, guild_id);
    let registry = default_registry_specs();
    let (next, item) = update(&rows, user_id, item_id, trigger, action, params, &registry)?;
    save_rows(data, guild_id, &next);
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item() -> ShortcutItem {
        let mut item = ShortcutItem {
            id: "42:1".to_string(),
            user_id: 42,
            trigger: "VC参加".to_string(),
            action: ShortcutAction::new("vc", "echo_start"),
            params: Some(vec![("delay".to_string(), ParamValue::Number(2.5))]),
        };
        item.action.options = vec![("legacy".to_string(), ParamValue::Bool(true))];
        item
    }

    #[test]
    fn json_round_trip() {
        let item = sample_item();
        let json = item_to_json(&item);
        assert_eq!(item_from_json(&json), Some(item));
        // params が無い行は params キー自体を持たない（Python 版どおり）。
        let mut bare = sample_item();
        bare.params = None;
        bare.action.options = Vec::new();
        let json = item_to_json(&bare);
        assert!(json.get("params").is_none());
        assert_eq!(item_from_json(&json), Some(bare));
        // 壊れた行は落とす。
        assert_eq!(item_from_json(&Json::Str("x".to_string())), None);
        assert_eq!(item_from_json(&Json::Obj(vec![])), None);
    }

    #[test]
    fn section_name_is_python_compatible() {
        assert_eq!(SECTION, "message_shortcuts");
    }
}
