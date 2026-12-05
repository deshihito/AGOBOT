//! ショートカット管理配線（原本: src/core/general/shortcuts.py +
//! src/core/general/shortcut_settings.py）。
//!
//! 設定は guild_settings の raw セクション "message_shortcuts"
//! （{"items": [行, ...]}）に Python 版と同形式で保存する。
//! 行の変換（Json ⇄ ShortcutItem）と純粋操作（add / update / remove /
//! matching）はロジック側（shortcut_settings.rs）を使い、ここでは
//! ストア読み書き・管理パネル・メッセージ実行フックを担う。
//!
//! 実行の委譲先は quick と同じ dispatch 群で、バッチ BT で
//! ActionSource::Message 経由に接続済み（vc / game は poise の
//! Context が必要なためメッセージ起点では案内文を返す）。
//! 登録フロー（begin_shortcut_registration）と編集フロー
//! （管理パネルの編集セレクト → quick の編集パネル）も接続済み。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, Message, ModalInteraction,
};

use super::econ::{now_epoch, wait_owner_action};
use super::quick::default_registry_specs;
use crate::features::game::party::{modal_field, prompt_modal};
use crate::features::{Data, Error};
use crate::logic::general::miq::is_miq_trigger;
use crate::logic::general::quick::ParamValue;
use crate::logic::general::quick::{convert_param_input, ActionSpec};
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

/// 編集セレクト（Python 版 ShortcutManagerView の編集導線、バッチ BT）。
fn edit_components(items: &[ShortcutItem]) -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = items
        .iter()
        .map(|item| CreateSelectMenuOption::new(item.trigger.clone(), item.id.clone()))
        .collect();
    if options.is_empty() {
        return Vec::new();
    }
    vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "shortcut:edit_pick",
            CreateSelectMenuKind::String { options },
        )
        .placeholder("編集するショートカットを選択"),
    )]
}

/// /general パネルからの入口（dispatch 値: "shortcut_manage"）。
/// 一覧表示・削除・編集（編集セレクト → quick の編集パネル）を行う。
/// 登録は各パネル側の「ショートカットに登録」ボタンが入口。
pub async fn open_panel(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    owner: u64,
) -> Result<(), Error> {
    let guild_id = source.guild_id().map(|g| g.get()).unwrap_or(0) as i64;
    let mine = crate::logic::general::shortcut_settings::for_user(
        &load_rows(data, guild_id),
        owner as i64,
    );
    let mut initial_components = manager_components();
    if !mine.is_empty() {
        initial_components.extend(delete_components(&mine));
        initial_components.extend(edit_components(&mine));
    }
    let mut notice: Option<String> = None;
    // Python 版 ShortcutManagerView は as_panel_v2 経由（Components V2）。
    let Some(message) = source
        .respond_cv2(
            http,
            &crate::shared::cv2::panel_data(&manager_embed(&mine, None), &initial_components),
            true,
        )
        .await
    else {
        return Ok(());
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
                components.extend(edit_components(&rows));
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
                    components.extend(edit_components(&rows_now));
                    components.extend(edit_components(&rows_now));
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
            "shortcut:edit_pick" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &action.data.kind
                {
                    if let Some(item_id) = values.first() {
                        let all = load_rows(data, guild_id);
                        if let Some(item) = all
                            .iter()
                            .find(|row| &row.id == item_id && row.user_id == owner as i64)
                        {
                            let root = item.action.root.clone().unwrap_or_default();
                            let value = item.action.value.clone().unwrap_or_default();
                            let specs = default_registry_specs();
                            if let Some(spec) =
                                specs.iter().find(|s| s.id == format!("{root}:{value}"))
                            {
                                let spec = spec.clone();
                                let params =
                                    crate::logic::general::shortcut_settings::effective_params(
                                        item,
                                    );
                                super::quick::open_edit_panel(
                                    http,
                                    data,
                                    &crate::features::action_source::ActionSource::Component(
                                        &action,
                                    ),
                                    &spec,
                                    Some(item.id.clone()),
                                    params,
                                )
                                .await;
                            }
                        }
                    }
                }
                // 編集パネルは別メッセージで開く。管理パネル側は
                // そのまま維持するため、以降の再描画を飛ばす。
                continue;
            }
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
            components.extend(edit_components(&rows_now));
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

/// メッセージでのトリガー実行フック（原本 ShortcutsMixin.execute_shortcut）。
/// main.rs の Message フックから呼ぶ。
///
/// 実行は Python 版 ShortcutMessageInteraction 相当の抽象
/// （ActionSource::Message）越しに quick と同じ dispatch へ委譲する
/// （バッチ BT）。vc / game の開始系は poise の Context が必要なため
/// メッセージ起点では実行できず、案内文を返す（台帳に理由を明記）。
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
    let root = item.action.root.clone().unwrap_or_default();
    let value = item.action.value.clone().unwrap_or_default();
    let specs = default_registry_specs();
    let Some(spec) = specs.iter().find(|s| s.id == format!("{root}:{value}")) else {
        return false;
    };
    let spec = spec.clone();
    let params = crate::logic::general::shortcut_settings::effective_params(&item);
    let source = crate::features::action_source::ActionSource::Message(msg);
    match root.as_str() {
        "general" | "support" | "help" => {
            super::quick::dispatch_action(ctx, data, &source, &spec, &params).await;
            true
        }
        "vc" | "game" => {
            let _ = msg
                .channel_id
                .send_message(
                    ctx,
                    serenity::CreateMessage::new().content(
                        "このショートカットはメッセージからは実行できません。/quick かパネルから実行してください。",
                    ),
                )
                .await;
            true
        }
        _ => false,
    }
}

/// ショートカット名モーダル（Python 版の名前入力モーダル）。
fn name_modal() -> CreateModal {
    CreateModal::new("shortcut:name", "ショートカット名").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "メッセージで送るトリガー（空白なし）",
                "trigger",
            )
            .max_length(80)
            .placeholder("例: VC参加")
            .required(true),
        ),
    ])
}

/// 登録の確定（名前モーダルの送信後）。同じトリガーが既にあれば
/// 編集として上書きする（Python 版の保存処理）。
#[allow(clippy::too_many_arguments)]
async fn finish_registration(
    http: &serenity::Context,
    data: &Data,
    submit: &ModalInteraction,
    guild_id: i64,
    user_id: i64,
    root: &str,
    spec: &ActionSpec,
    params: Option<Vec<(String, ParamValue)>>,
) {
    let trigger = modal_field(submit, "trigger");
    let mut action = ShortcutAction::new(root, &spec.value);
    action.genre = Some(spec.genre.clone());
    let existing_id = load_rows(data, guild_id)
        .into_iter()
        .find(|item| item.user_id == user_id && item.trigger == trigger)
        .map(|item| item.id);
    let (result, edited) = match &existing_id {
        Some(item_id) => (
            update_shortcut(
                data,
                guild_id,
                user_id,
                item_id,
                Some(&trigger),
                Some(action),
                params,
            ),
            true,
        ),
        None => (
            register_shortcut(data, guild_id, user_id, &trigger, action, params),
            false,
        ),
    };
    match result {
        Ok(item) => {
            let embed = CreateEmbed::new()
                .title(if edited {
                    "ショートカットを編集しました。"
                } else {
                    "ショートカットを登録しました。"
                })
                .description(format!("トリガー: `{}`", item.trigger))
                .color(0x2ECC71);
            let _ = submit
                .create_response(
                    http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .embed(embed)
                            .ephemeral(true),
                    ),
                )
                .await;
        }
        Err(message) => {
            let _ = submit
                .create_response(
                    http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(message)
                            .ephemeral(true),
                    ),
                )
                .await;
        }
    }
}

/// パネルの「⭐ ショートカットに登録」ボタンの処理
/// （Python 版 begin_shortcut_registration、バッチ BT）。
/// パラメータを持つ機能では先にパラメータ設定ビューを挟む。
pub async fn begin_shortcut_registration(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    root: &str,
    selected_action: Option<String>,
    _shortcut_mode: bool,
) {
    let source = crate::features::action_source::ActionSource::Component(interaction);
    let Some(value) = selected_action else {
        let _ = source
            .respond_ephemeral(http, "機能を選択してから押してください。")
            .await;
        return;
    };
    let specs = default_registry_specs();
    let Some(spec) = specs.iter().find(|s| s.id == format!("{root}:{value}")) else {
        return;
    };
    let spec = spec.clone();
    let Some(guild_id) = interaction.guild_id.map(|g| g.get() as i64) else {
        return;
    };
    let user_id = interaction.user.id.get();
    let shard = http.shard.clone();

    if spec.params.is_empty() {
        if let Some(submit) = prompt_modal(
            http,
            &shard,
            interaction,
            name_modal(),
            "shortcut:name",
            user_id,
            300,
        )
        .await
        {
            finish_registration(
                http,
                data,
                &submit,
                guild_id,
                user_id as i64,
                root,
                &spec,
                None,
            )
            .await;
        }
        return;
    }

    // パラメータ設定ビュー（choice/bool はセレクト、数値・テキストは
    // 「パラメータ設定」モーダル、決定/スキップで名前モーダルへ）。
    let mut rows: Vec<CreateActionRow> = Vec::new();
    let mut has_modal_params = false;
    for param in &spec.params {
        match param.param_type.as_str() {
            "choice" => {
                let options: Vec<CreateSelectMenuOption> = param
                    .choices
                    .iter()
                    .map(|(label, value)| CreateSelectMenuOption::new(label.clone(), value.clone()))
                    .collect();
                if !options.is_empty() {
                    rows.push(CreateActionRow::SelectMenu(
                        CreateSelectMenu::new(
                            format!("shortcut_params:choice:{}", param.name),
                            CreateSelectMenuKind::String { options },
                        )
                        .placeholder(param.label_or_name().to_string()),
                    ));
                }
            }
            "bool" => {
                rows.push(CreateActionRow::SelectMenu(
                    CreateSelectMenu::new(
                        format!("shortcut_params:choice:{}", param.name),
                        CreateSelectMenuKind::String {
                            options: vec![
                                CreateSelectMenuOption::new("はい", "true"),
                                CreateSelectMenuOption::new("いいえ", "false"),
                            ],
                        },
                    )
                    .placeholder(param.label_or_name().to_string()),
                ));
            }
            _ => {
                has_modal_params = true;
            }
        }
    }
    if has_modal_params {
        rows.push(CreateActionRow::Buttons(vec![CreateButton::new(
            "shortcut_params:modal",
        )
        .label("パラメータ設定")
        .style(ButtonStyle::Primary)]));
    }
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new("shortcut_params:commit")
            .label("決定")
            .style(ButtonStyle::Success),
        CreateButton::new("shortcut_params:skip")
            .label("スキップ")
            .style(ButtonStyle::Secondary),
    ]));
    let Some(message) = source
        .respond_with(
            http,
            Some("パラメータを設定してください。".to_string()),
            None,
            rows,
            Vec::new(),
            true,
        )
        .await
    else {
        return;
    };
    let mut chosen: Vec<(String, ParamValue)> = Vec::new();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, user_id, PANEL_TIMEOUT).await
        else {
            return;
        };
        let custom_id = action.data.custom_id.clone();
        if let Some(name) = custom_id.strip_prefix("shortcut_params:choice:") {
            let name = name.to_string();
            if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                &action.data.kind
            {
                if let Some(raw) = values.first() {
                    let param = spec.params.iter().find(|p| p.name == name);
                    let value = match param.map(|p| p.param_type.as_str()) {
                        Some("bool") => ParamValue::Bool(raw == "true"),
                        _ => ParamValue::Text(raw.clone()),
                    };
                    chosen.retain(|(k, _)| k != &name);
                    chosen.push((name, value));
                }
            }
            let _ = action
                .create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await;
            continue;
        }
        match custom_id.as_str() {
            "shortcut_params:modal" => {
                let fields: Vec<_> = spec
                    .params
                    .iter()
                    .filter(|p| !matches!(p.param_type.as_str(), "choice" | "bool"))
                    .collect();
                let modal = CreateModal::new("shortcut:params", "パラメータ設定").components(
                    fields
                        .iter()
                        .take(5)
                        .map(|param| {
                            CreateActionRow::InputText(
                                CreateInputText::new(
                                    InputTextStyle::Short,
                                    param.label_or_name().to_string(),
                                    param.name.clone(),
                                )
                                .required(param.required),
                            )
                        })
                        .collect::<Vec<_>>(),
                );
                if let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &action,
                    modal,
                    "shortcut:params",
                    user_id,
                    300,
                )
                .await
                {
                    let mut error: Option<String> = None;
                    for param in &fields {
                        let raw = modal_field(&submit, &param.name);
                        if raw.is_empty() && !param.required {
                            continue;
                        }
                        match convert_param_input(param, &raw) {
                            Ok(value) => {
                                chosen.retain(|(k, _)| k != &param.name);
                                chosen.push((param.name.clone(), value));
                            }
                            Err(message) => {
                                error = Some(message);
                                break;
                            }
                        }
                    }
                    match error {
                        Some(message) => {
                            let _ = crate::features::game::party::respond_modal_ephemeral(
                                http, &submit, &message,
                            )
                            .await;
                        }
                        None => {
                            let _ = crate::features::game::party::respond_modal_ephemeral(
                                http,
                                &submit,
                                "パラメータを設定しました。",
                            )
                            .await;
                        }
                    }
                }
            }
            "shortcut_params:commit" | "shortcut_params:skip" => {
                let params = if custom_id == "shortcut_params:commit" && !chosen.is_empty() {
                    Some(chosen.clone())
                } else {
                    None
                };
                if let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &action,
                    name_modal(),
                    "shortcut:name",
                    user_id,
                    300,
                )
                .await
                {
                    finish_registration(
                        http,
                        data,
                        &submit,
                        guild_id,
                        user_id as i64,
                        root,
                        &spec,
                        params,
                    )
                    .await;
                }
                return;
            }
            _ => return,
        }
    }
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
