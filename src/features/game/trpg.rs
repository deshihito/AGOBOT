//! AI TRPG 配線（原本: src/core/game/trpg/cog.py + gm.py）。
//!
//! キャラシートは trpg_characters.json に Python 版と同形式で保存する。
//! セッションは Data の trpg_sessions（スレッド/チャンネル単位）に置き、
//! game_restore にチェックポイントを保存する（board::save_session 経由）。
//! GM パネル（trpg: 接頭辞）と宣言収集は main.rs のルーティングで受ける。
//! GM のモデル選択は Python 版どおり DeepAI の一覧から haiku 系を優先する。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, CreateThread, InputTextStyle,
    Message,
};

use super::board;
use super::lobby::{respond_ephemeral, start_ephemeral};
use super::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::general::econ::{disable_components, wait_owner_action};
use crate::features::{Context, Data, Error};
use crate::logic::game::trpg::gm::{
    build_resolve_messages, fallback_resolution, normalize_resolution, parse_gm_json, ChatMessage,
    GmResolution, PREFERRED_MODEL_HINT,
};
use crate::logic::game::trpg::json::Json as TrpgJson;
use crate::logic::game::trpg::packs::{get_pack, Pack, Scenario, PACK_ORDER};
use crate::logic::game::trpg::session::{Phase, TrpgSession};
use crate::logic::game::trpg::store::CharacterStore;
use crate::logic::game::trpg::system::{
    abilities_text, create_character, dodge_for, full_sheet_text, max_hp_for, roll_abilities,
    sheet_text, skill_table_for_pack, Character, MAX_REROLLS,
};
use crate::logic::general::ai::{obj as ai_obj, Json as AiJson};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

pub const GAME_ID: &str = "trpg";
pub const GAME_NAME: &str = "AI TRPG";
const LOBBY_TIMEOUT: Duration = Duration::from_secs(1800);
const PANEL_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_PLAYERS: usize = 4;

/// キャラシートの保存ストア。
pub struct TrpgFeature {
    file: JsonStore,
    pub characters: CharacterStore,
    rng: StdRng,
}

/// support Json → trpg Json（形は同一）。
fn to_trpg(value: &Json) -> TrpgJson {
    match value {
        Json::Null => TrpgJson::Null,
        Json::Bool(b) => TrpgJson::Bool(*b),
        Json::Int(n) => TrpgJson::Int(*n),
        Json::Num(n) => TrpgJson::Num(*n),
        Json::Str(s) => TrpgJson::Str(s.clone()),
        Json::Arr(items) => TrpgJson::Arr(items.iter().map(to_trpg).collect()),
        Json::Obj(pairs) => {
            TrpgJson::Obj(pairs.iter().map(|(k, v)| (k.clone(), to_trpg(v))).collect())
        }
    }
}

/// trpg Json → support Json（形は同一）。
fn to_support(value: &TrpgJson) -> Json {
    match value {
        TrpgJson::Null => Json::Null,
        TrpgJson::Bool(b) => Json::Bool(*b),
        TrpgJson::Int(n) => Json::Int(*n),
        TrpgJson::Num(n) => Json::Num(*n),
        TrpgJson::Str(s) => Json::Str(s.clone()),
        TrpgJson::Arr(items) => Json::Arr(items.iter().map(to_support).collect()),
        TrpgJson::Obj(pairs) => Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_support(v)))
                .collect(),
        ),
    }
}

impl TrpgFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("TRPG_CHARACTERS_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/trpg_characters.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let characters = CharacterStore::from_json(&to_trpg(file.state()));
        Self {
            file,
            characters,
            rng,
        }
    }

    fn sync(&mut self) {
        let state = to_support(&self.characters.to_json());
        self.file.update(|slot| *slot = state);
        self.file.flush();
    }
}

// ---------------------------------------------------------------------------
// GM 呼び出し（gm.py）
// ---------------------------------------------------------------------------

async fn pick_model(data: &Data) -> Option<String> {
    let models = data.ai.clients.deepai_models_cache().await;
    models
        .iter()
        .find(|model| model.id.contains(PREFERRED_MODEL_HINT))
        .map(|model| model.id.clone())
        .or_else(|| models.first().map(|model| model.id.clone()))
}

fn extract_content(payload: &AiJson) -> Option<String> {
    let content = payload
        .get("choices")
        .and_then(|c| c.as_arr())
        .and_then(|items| items.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))?;
    let text = match content {
        AiJson::Arr(parts) => parts
            .iter()
            .filter_map(|part| match part {
                AiJson::Obj(_) => part
                    .get("text")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        AiJson::Null => String::new(),
        AiJson::Str(text) => text.clone(),
        _ => return None,
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

async fn gm_chat(data: &Data, messages: &[ChatMessage], max_tokens: i64) -> Option<String> {
    let model = pick_model(data).await?;
    let ai_messages: Vec<AiJson> = messages
        .iter()
        .map(|message| {
            ai_obj(vec![
                ("role", AiJson::Str(message.role.clone())),
                ("content", AiJson::Str(message.content.clone())),
            ])
        })
        .collect();
    let payload = data
        .ai
        .clients
        .deepai_chat_completion(&model, &ai_messages, max_tokens, None, None, None)
        .await
        .ok()?;
    extract_content(&payload)
}

/// シナリオ生成（Python 版 generate_scenario）。失敗時は公式台本。
async fn generate_scenario(data: &Data, pack: &Pack) -> Scenario {
    let prompt = format!(
        "あなたは TRPG のシナリオ作者です。テーマ「{}」（{}）で、Discord で60〜90分で遊べる短編シナリオの台本を JSON だけで作ってください。キーは title, premise, handout, locations(3〜5件), npcs([{{name, personality, knows, secret}}]), clues([{{id, text, gate}}]), endings(2件) です。手がかりは2〜3件、秘密は npcs と clues の gate の裏に置き、プレイヤーが知る前提情報は handout にだけ書いてください。",
        pack.name, pack.tone
    );
    let messages = vec![ChatMessage {
        role: "user".to_string(),
        content: prompt,
    }];
    if let Some(text) = gm_chat(data, &messages, 2000).await {
        if let Some(parsed) = parse_gm_json(Some(&text)) {
            let has_keys = ["title", "premise", "locations", "npcs", "endings"]
                .iter()
                .all(|key| parsed.get(key).is_some());
            if has_keys {
                return Scenario::from_json(&parsed);
            }
        }
    }
    pack.scenario.clone()
}

/// ターン解決（Python 版 resolve_turn）。失敗時は定型解決。
async fn resolve_turn(
    data: &Data,
    session: &TrpgSession,
    declarations: Vec<crate::logic::game::trpg::session::Declaration>,
    check_results: Vec<crate::logic::game::trpg::session::CheckResult>,
) -> GmResolution {
    let messages = build_resolve_messages(session, &declarations, &check_results);
    if let Some(text) = gm_chat(data, &messages, 1800).await {
        if let Some(parsed) = parse_gm_json(Some(&text)) {
            if let Some(resolution) = normalize_resolution(&parsed) {
                return resolution;
            }
        }
    }
    fallback_resolution(session, &declarations)
}

// ---------------------------------------------------------------------------
// セッション保存（game_restore）
// ---------------------------------------------------------------------------

fn session_key(session: &TrpgSession) -> u64 {
    session.thread_id.unwrap_or(session.channel_id).max(0) as u64
}

fn save_session(data: &Data, session: &TrpgSession, guild_id: u64) {
    board::save_session(
        &data.restore_ctx(),
        GAME_ID,
        session_key(session),
        guild_id,
        to_support(&session.to_json()),
    );
}

fn clear_session(data: &Data, session: &TrpgSession) {
    board::clear_session(&data.restore_ctx(), GAME_ID, session_key(session));
}

fn gm_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("trpg:resolve")
            .label("GM進行")
            .style(ButtonStyle::Primary),
        CreateButton::new("trpg:roll")
            .label("判定を振る")
            .style(ButtonStyle::Success),
        CreateButton::new("trpg:status")
            .label("状態を見る")
            .style(ButtonStyle::Secondary),
        CreateButton::new("trpg:end")
            .label("終了する（ホスト）")
            .style(ButtonStyle::Danger),
    ])]
}

fn gm_embed(session: &TrpgSession) -> CreateEmbed {
    CreateEmbed::new()
        .title(format!("🎲 {GAME_NAME}"))
        .description(session.party_status_text())
}

/// GM パネルをセッションチャンネルへ送る。
async fn send_gm_panel(http: &serenity::Context, session: &TrpgSession) {
    let _ = ChannelId::new(session_key(session))
        .send_message(
            http,
            CreateMessage::new()
                .embed(gm_embed(session))
                .components(gm_components()),
        )
        .await;
}

// ---------------------------------------------------------------------------
// キャラ作成・管理（本人 ephemeral）
// ---------------------------------------------------------------------------

fn preview_text(pack: &Pack, abilities: &[(String, i64)]) -> String {
    let hp = max_hp_for(abilities);
    let dodge = dodge_for(abilities);
    let mut line = format!("能力: {}\nHP {hp}　回避 {dodge}", abilities_text(abilities));
    if pack.mental {
        let mental = abilities
            .iter()
            .find(|(name, _)| name == "精神")
            .map(|(_, value)| *value)
            .unwrap_or(0);
        line += &format!("　精神 {mental}");
    }
    line
}

fn create_components(pack: &Pack, rerolls_left: usize) -> Vec<CreateActionRow> {
    let occupation_options: Vec<CreateSelectMenuOption> = pack
        .occupations
        .iter()
        .map(|(name, _)| CreateSelectMenuOption::new(name.clone(), name.clone()))
        .collect();
    let interest_options: Vec<CreateSelectMenuOption> = skill_table_for_pack(pack)
        .iter()
        .take(25)
        .map(|(name, _)| CreateSelectMenuOption::new(name.clone(), name.clone()))
        .collect();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "trpg:create:occupation",
                CreateSelectMenuKind::String {
                    options: occupation_options,
                },
            )
            .placeholder("職業を選ぶ"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "trpg:create:interests",
                CreateSelectMenuKind::String {
                    options: interest_options,
                },
            )
            .placeholder("興味技能を2つまで選ぶ（任意）")
            .min_values(0)
            .max_values(2),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("trpg:create:reroll")
                .label(format!("能力値を振り直す（残り{rerolls_left}回）"))
                .style(ButtonStyle::Secondary)
                .disabled(rerolls_left == 0),
            CreateButton::new("trpg:create:make")
                .label("名前を決めて作成")
                .style(ButtonStyle::Primary),
        ]),
    ]
}

/// キャラ作成ビューを進行する（Python 版 _CharacterCreateView）。
pub async fn drive_create_panel(
    http: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
    pack: &'static Pack,
) {
    let shard = http.shard.clone();
    let mut abilities = {
        let mut trpg = data.trpg.lock().unwrap();
        roll_abilities(&mut trpg.rng)
    };
    let mut rerolls_left = MAX_REROLLS;
    let mut occupation: Option<String> = None;
    let mut interests: Vec<String> = Vec::new();
    let Ok(message) = start_ephemeral(
        http,
        interaction,
        &preview_text(pack, &abilities),
        create_components(pack, rerolls_left),
    )
    .await
    else {
        return;
    };
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return;
        };
        match action.data.custom_id.as_str() {
            "trpg:create:occupation" | "trpg:create:interests" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &action.data.kind
                {
                    if action.data.custom_id == "trpg:create:occupation" {
                        occupation = values.first().cloned();
                    } else {
                        interests = values.clone();
                    }
                }
                let _ = action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(preview_text(pack, &abilities))
                                .components(create_components(pack, rerolls_left)),
                        ),
                    )
                    .await;
            }
            "trpg:create:reroll" => {
                if rerolls_left == 0 {
                    let _ = respond_ephemeral(http, &action, "振り直しはもう使えません。").await;
                    continue;
                }
                abilities = {
                    let mut trpg = data.trpg.lock().unwrap();
                    roll_abilities(&mut trpg.rng)
                };
                rerolls_left -= 1;
                let _ = action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(preview_text(pack, &abilities))
                                .components(create_components(pack, rerolls_left)),
                        ),
                    )
                    .await;
            }
            "trpg:create:make" => {
                let Some(occupation_name) = occupation.clone() else {
                    let _ = respond_ephemeral(http, &action, "先に職業を選んでください。").await;
                    continue;
                };
                let modal = CreateModal::new("trpg:create:name_modal", "キャラクター作成")
                    .components(vec![
                        CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, "名前", "name")
                                .max_length(32)
                                .required(true),
                        ),
                        CreateActionRow::InputText(
                            CreateInputText::new(
                                InputTextStyle::Paragraph,
                                "背景（任意）",
                                "background",
                            )
                            .max_length(200)
                            .required(false),
                        ),
                    ]);
                let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &action,
                    modal,
                    "trpg:create:name_modal",
                    owner,
                    300,
                )
                .await
                else {
                    continue;
                };
                let name = modal_field(&submit, "name");
                let background = modal_field(&submit, "background");
                let character = {
                    let mut trpg = data.trpg.lock().unwrap();
                    let interest_refs: Vec<&str> = interests.iter().map(|s| s.as_str()).collect();
                    create_character(
                        &name,
                        &occupation_name,
                        &background,
                        pack,
                        &interest_refs,
                        Some(&abilities),
                        &mut trpg.rng,
                    )
                };
                // 確認ビュー（保存/やめる）。モーダル応答として新規 ephemeral で出す。
                let responded = submit
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content(full_sheet_text(&character))
                                .ephemeral(true)
                                .components(vec![CreateActionRow::Buttons(vec![
                                    CreateButton::new("trpg:create:save")
                                        .label("保存する")
                                        .style(ButtonStyle::Primary),
                                    CreateButton::new("trpg:create:cancel")
                                        .label("やめる")
                                        .style(ButtonStyle::Secondary),
                                ])]),
                        ),
                    )
                    .await;
                let Ok(()) = responded else {
                    return;
                };
                let Ok(confirm_message) = submit.get_response(http).await else {
                    return;
                };
                let Some(decision) =
                    wait_owner_action(http, &shard, &confirm_message, owner, PANEL_TIMEOUT).await
                else {
                    disable_components(http, &confirm_message).await;
                    return;
                };
                if decision.data.custom_id == "trpg:create:save" {
                    {
                        let mut trpg = data.trpg.lock().unwrap();
                        trpg.characters.put(owner as i64, &character);
                        trpg.sync();
                    }
                    let _ = decision
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(format!("保存しました。\n{}", sheet_text(&character)))
                                    .components(Vec::new()),
                            ),
                        )
                        .await;
                } else {
                    let _ = decision
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content("保存をやめました。")
                                    .components(Vec::new()),
                            ),
                        )
                        .await;
                }
                disable_components(http, &message).await;
                return;
            }
            _ => {}
        }
    }
}

/// シート管理ビューを進行する（Python 版 _CharacterManageView）。
pub async fn drive_manage_panel(
    http: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
    pack: &'static Pack,
) {
    let shard = http.shard.clone();
    let character = data
        .trpg
        .lock()
        .unwrap()
        .characters
        .get(owner as i64, &pack.id);
    let (body, buttons) = match &character {
        None => (
            format!("「{}」のキャラクターはまだありません。", pack.name),
            vec![CreateButton::new("trpg:manage:create")
                .label("作成する")
                .style(ButtonStyle::Primary)],
        ),
        Some(character) => (
            full_sheet_text(character),
            vec![
                CreateButton::new("trpg:manage:edit")
                    .label("名前・背景を編集")
                    .style(ButtonStyle::Secondary),
                CreateButton::new("trpg:manage:create")
                    .label("作り直す")
                    .style(ButtonStyle::Primary),
                CreateButton::new("trpg:manage:delete")
                    .label("削除する")
                    .style(ButtonStyle::Danger),
            ],
        ),
    };
    let Ok(message) = start_ephemeral(
        http,
        interaction,
        &body,
        vec![CreateActionRow::Buttons(buttons)],
    )
    .await
    else {
        return;
    };
    let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await else {
        disable_components(http, &message).await;
        return;
    };
    match action.data.custom_id.as_str() {
        "trpg:manage:create" => {
            drive_create_panel(http, data, &action, owner, pack).await;
        }
        "trpg:manage:edit" => {
            let current = data
                .trpg
                .lock()
                .unwrap()
                .characters
                .get(owner as i64, &pack.id);
            let Some(current) = current else {
                let _ = respond_ephemeral(http, &action, "シートがありません。").await;
                return;
            };
            let modal =
                CreateModal::new("trpg:manage:edit_modal", "名前・背景を編集").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "名前", "name")
                            .max_length(32)
                            .required(true)
                            .value(current.name.clone()),
                    ),
                    CreateActionRow::InputText(
                        CreateInputText::new(
                            InputTextStyle::Paragraph,
                            "背景（任意）",
                            "background",
                        )
                        .max_length(200)
                        .required(false)
                        .value(current.background.clone()),
                    ),
                ]);
            let Some(submit) = prompt_modal(
                http,
                &shard,
                &action,
                modal,
                "trpg:manage:edit_modal",
                owner,
                300,
            )
            .await
            else {
                return;
            };
            let name = modal_field(&submit, "name");
            let background = modal_field(&submit, "background");
            let updated = {
                let mut trpg = data.trpg.lock().unwrap();
                let mut character = current.clone();
                let trimmed: String = name.trim().chars().take(32).collect();
                if !trimmed.is_empty() {
                    character.name = trimmed;
                }
                character.background = background.chars().take(200).collect();
                trpg.characters.put(owner as i64, &character);
                trpg.sync();
                character
            };
            let _ = respond_modal_ephemeral(
                http,
                &submit,
                &format!("編集しました。\n{}", full_sheet_text(&updated)),
            )
            .await;
        }
        "trpg:manage:delete" => {
            let Some(current) = character else {
                let _ = respond_ephemeral(http, &action, "シートがありません。").await;
                return;
            };
            let Ok(confirm) = start_ephemeral(
                http,
                &action,
                &format!("「{}」を削除しますか？", current.name),
                vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("trpg:manage:delete_yes")
                        .label("削除する")
                        .style(ButtonStyle::Danger),
                    CreateButton::new("trpg:manage:delete_no")
                        .label("やめる")
                        .style(ButtonStyle::Secondary),
                ])],
            )
            .await
            else {
                return;
            };
            if let Some(decision) =
                wait_owner_action(http, &shard, &confirm, owner, PANEL_TIMEOUT).await
            {
                if decision.data.custom_id == "trpg:manage:delete_yes" {
                    let deleted = {
                        let mut trpg = data.trpg.lock().unwrap();
                        let deleted = trpg.characters.delete(owner as i64, &pack.id);
                        if deleted {
                            trpg.sync();
                        }
                        deleted
                    };
                    let _ = decision
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(if deleted {
                                        "削除しました。"
                                    } else {
                                        "シートはすでにありません。"
                                    })
                                    .components(Vec::new()),
                            ),
                        )
                        .await;
                } else {
                    let _ = decision
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content("削除をやめました。")
                                    .components(Vec::new()),
                            ),
                        )
                        .await;
                }
            }
        }
        _ => {}
    }
    disable_components(http, &message).await;
}

// ---------------------------------------------------------------------------
// ロビー（テーマ選択＋参加＋開始）
// ---------------------------------------------------------------------------

fn lobby_embed(pack: &Pack, players: &[u64]) -> CreateEmbed {
    let names = if players.is_empty() {
        "まだいません".to_string()
    } else {
        players
            .iter()
            .map(|uid| format!("<@{uid}>"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    CreateEmbed::new()
        .title(format!("🎲 {GAME_NAME}"))
        .description(format!(
            "テーマ: **{}**\nAIがGMを務めるTRPGです。参加にはテーマごとのキャラクターが必要です（「キャラ作成・シート」から作成できます）。\n参加者（{}/{}名）: {}",
            pack.name,
            players.len(),
            MAX_PLAYERS,
            names
        ))
}

fn lobby_components() -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = PACK_ORDER
        .iter()
        .map(|id| {
            let pack = get_pack(id);
            CreateSelectMenuOption::new(pack.name.clone(), pack.id.clone())
        })
        .collect();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new("trpg:pack", CreateSelectMenuKind::String { options })
                .placeholder("テーマを選ぶ"),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("trpg:join")
                .label("参加する")
                .style(ButtonStyle::Success),
            CreateButton::new("trpg:sheet")
                .label("キャラ作成・シート")
                .style(ButtonStyle::Secondary),
            CreateButton::new("trpg:start")
                .label("開始する（ホスト）")
                .style(ButtonStyle::Primary),
        ]),
    ]
}

/// /game ハブ・スラッシュからの入口（ロビーを出して開始まで回す）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let channel_id = ctx.channel_id();
    if !super::party::try_begin(data, channel_id.get(), GAME_ID) {
        ctx.send(
            CreateReply::default()
                .content("このチャンネルではすでに募集中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_lobby(ctx).await;
    super::party::finish(data, channel_id.get(), GAME_ID);
    result
}

async fn run_lobby(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let http: &serenity::Context = ctx.serenity_context();
    let shard = http.shard.clone();
    let host = ctx.author().id;
    let mut pack: &'static Pack = get_pack(PACK_ORDER[0]);
    let mut players: Vec<u64> = Vec::new();
    let message = ctx
        .send(
            CreateReply::default()
                .embed(lobby_embed(pack, &players))
                .components(lobby_components()),
        )
        .await?
        .into_message()
        .await?;
    let mut collector = message
        .await_component_interactions(&shard)
        .timeout(LOBBY_TIMEOUT)
        .stream();
    while let Some(action) = collector.next().await {
        let user = action.user.id.get();
        match action.data.custom_id.as_str() {
            "trpg:pack" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &action.data.kind
                {
                    if let Some(id) = values.first() {
                        pack = get_pack(id);
                    }
                }
                let _ = action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(lobby_embed(pack, &players))
                                .components(lobby_components()),
                        ),
                    )
                    .await;
            }
            "trpg:join" => {
                let has_character = data
                    .trpg
                    .lock()
                    .unwrap()
                    .characters
                    .get(user as i64, &pack.id)
                    .is_some();
                if !has_character {
                    let note = format!(
                        "まず「{}」のキャラクターを作ってください。作り終わったらもう一度「参加する」を押してください。",
                        pack.name
                    );
                    let _ = respond_ephemeral(http, &action, &note).await;
                    drive_create_panel(http, data, &action, user, pack).await;
                    continue;
                }
                if players.contains(&user) {
                    let _ = action
                        .create_response(
                            http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .embed(lobby_embed(pack, &players))
                                    .components(lobby_components()),
                            ),
                        )
                        .await;
                    continue;
                }
                if players.len() >= MAX_PLAYERS {
                    let _ = respond_ephemeral(http, &action, "満員です。").await;
                    continue;
                }
                players.push(user);
                let _ = action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(lobby_embed(pack, &players))
                                .components(lobby_components()),
                        ),
                    )
                    .await;
            }
            "trpg:sheet" => {
                let has_character = data
                    .trpg
                    .lock()
                    .unwrap()
                    .characters
                    .get(user as i64, &pack.id)
                    .is_some();
                if has_character {
                    drive_manage_panel(http, data, &action, user, pack).await;
                } else {
                    drive_create_panel(http, data, &action, user, pack).await;
                }
            }
            "trpg:start" => {
                if action.user.id != host {
                    let _ =
                        respond_ephemeral(http, &action, "開始できるのはホストだけです。").await;
                    continue;
                }
                let _ = action
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await;
                let characters: Vec<(i64, Character)> = players
                    .iter()
                    .filter_map(|uid| {
                        data.trpg
                            .lock()
                            .unwrap()
                            .characters
                            .get(*uid as i64, &pack.id)
                            .map(|character| (*uid as i64, character))
                    })
                    .collect();
                if characters.is_empty() {
                    let _ = action
                        .create_followup(
                            http,
                            serenity::CreateInteractionResponseFollowup::new()
                                .content("参加者のキャラクターがまだありません。")
                                .ephemeral(true),
                        )
                        .await;
                    continue;
                }
                let scenario = generate_scenario(data, pack).await;
                let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
                let origin_channel = ctx.channel_id().get();
                // ロビーメッセージにスレッドを作る（失敗時はチャンネル内進行）。
                let thread_id = match message
                    .channel_id
                    .create_thread_from_message(
                        http,
                        message.id,
                        CreateThread::new(format!("TRPG「{}」", scenario.title))
                            .auto_archive_duration(serenity::AutoArchiveDuration::OneWeek),
                    )
                    .await
                {
                    Ok(thread) => Some(thread.id.get()),
                    Err(_) => None,
                };
                let session = TrpgSession::new(
                    origin_channel as i64,
                    thread_id.map(|id| id as i64),
                    host.get() as i64,
                    pack,
                    scenario,
                    characters,
                );
                let key = session_key(&session);
                let session = Arc::new(Mutex::new(session));
                data.trpg_sessions
                    .lock()
                    .unwrap()
                    .insert(key, Arc::clone(&session));
                let snapshot = session.lock().unwrap().clone();
                save_session(data, &snapshot, guild_id);
                // 導入文＋GM パネル。
                let intro_channel = ChannelId::new(key);
                let mentions = snapshot
                    .player_ids()
                    .iter()
                    .map(|uid| format!("<@{uid}>"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let intro = format!(
                    "# 🎲 {}\n{}\n\n**ハンドアウト**\n{}\n\n参加者: {}\n行動や発言はこのスレッドにそのまま書いてください。キャラ外の発言は行頭に `//` を付けてください。\n全員の宣言が揃ったら「GM進行」を押してください。",
                    snapshot.scenario.title,
                    snapshot.scenario.premise,
                    snapshot.scenario.handout,
                    mentions
                );
                let _ = intro_channel
                    .send_message(http, CreateMessage::new().content(intro))
                    .await;
                send_gm_panel(http, &snapshot).await;
                let _ = action
                    .create_followup(
                        http,
                        serenity::CreateInteractionResponseFollowup::new()
                            .content("開始しました。")
                            .ephemeral(true),
                    )
                    .await;
                disable_components(http, &message).await;
                return Ok(());
            }
            _ => {}
        }
    }
    disable_components(http, &message).await;
    Ok(())
}

/// TRPG スラッシュコマンド。
#[poise::command(slash_command)]
pub async fn trpg(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

// ---------------------------------------------------------------------------
// GM パネル操作（main.rs ルーティング）
// ---------------------------------------------------------------------------

fn find_session(data: &Data, channel_id: u64) -> Option<Arc<Mutex<TrpgSession>>> {
    data.trpg_sessions.lock().unwrap().get(&channel_id).cloned()
}

pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) {
    let http = ctx;
    let channel_id = interaction.channel_id.get();
    let Some(session_lock) = find_session(data, channel_id) else {
        let _ = respond_ephemeral(http, interaction, "進行中のセッションがありません。").await;
        return;
    };
    let user = interaction.user.id.get();
    match interaction.data.custom_id.as_str() {
        "trpg:status" => {
            let (status, sheet) = {
                let session = session_lock.lock().unwrap();
                let sheet = session
                    .character_of(user as i64)
                    .map(full_sheet_text)
                    .unwrap_or_else(|| "自分のシートはありません。".to_string());
                (session.party_status_text(), sheet)
            };
            let _ = respond_ephemeral(http, interaction, &format!("{status}\n\n{sheet}")).await;
        }
        "trpg:roll" => {
            let result = {
                let mut session = session_lock.lock().unwrap();
                let mut trpg = data.trpg.lock().unwrap();
                session.roll_pending_check(user as i64, &mut trpg.rng)
            };
            match result {
                None => {
                    let _ =
                        respond_ephemeral(http, interaction, "あなた宛の判定はありません。").await;
                }
                Some(result) => {
                    let _ = interaction
                        .create_response(
                            http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content(format!(
                                    "🎲 {} の{}判定: 出目 **{}** / 実効値 {} → **{}**",
                                    result.name,
                                    result.skill,
                                    result.roll,
                                    result.effective,
                                    result.level_label()
                                )),
                            ),
                        )
                        .await;
                    let snapshot = session_lock.lock().unwrap().clone();
                    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
                    save_session(data, &snapshot, guild_id);
                }
            }
        }
        "trpg:end" => {
            let is_host = {
                let session = session_lock.lock().unwrap();
                session.host_id == user as i64
            };
            if !is_host {
                let _ =
                    respond_ephemeral(http, interaction, "終了できるのはホストだけです。").await;
                return;
            }
            {
                let mut session = session_lock.lock().unwrap();
                session.phase = Phase::Ended;
            }
            let snapshot = session_lock.lock().unwrap().clone();
            clear_session(data, &snapshot);
            data.trpg_sessions.lock().unwrap().remove(&channel_id);
            let _ = interaction
                .create_response(
                    http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("ホストによりセッションを終了しました。"),
                    ),
                )
                .await;
        }
        "trpg:resolve" => {
            resolve_turn_flow(http, data, interaction, &session_lock).await;
        }
        _ => {}
    }
}

async fn resolve_turn_flow(
    http: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    session_lock: &Arc<Mutex<TrpgSession>>,
) {
    let user = interaction.user.id.get();
    // 前段チェック（Python 版 _on_resolve）。応答はロックを解放してから行う。
    enum PreCheck {
        NoSession,
        NotPlayer,
        Resolving,
        NoDeclarations,
        Go(
            Vec<crate::logic::game::trpg::session::Declaration>,
            Vec<crate::logic::game::trpg::session::CheckResult>,
        ),
    }
    let pre_check = {
        let mut session = session_lock.lock().unwrap();
        if session.phase != Phase::Playing {
            PreCheck::NoSession
        } else if !session.player_ids().contains(&(user as i64)) {
            PreCheck::NotPlayer
        } else if session.resolving {
            PreCheck::Resolving
        } else if session.declarations.is_empty() && session.check_results.is_empty() {
            PreCheck::NoDeclarations
        } else {
            session.resolving = true;
            PreCheck::Go(
                std::mem::take(&mut session.declarations),
                std::mem::take(&mut session.check_results),
            )
        }
    };
    let (declarations, check_results) = match pre_check {
        PreCheck::NoSession => {
            let _ = respond_ephemeral(http, interaction, "進行中のセッションがありません。").await;
            return;
        }
        PreCheck::NotPlayer => {
            let _ = respond_ephemeral(http, interaction, "参加者だけが進行できます。").await;
            return;
        }
        PreCheck::Resolving => {
            let _ = respond_ephemeral(http, interaction, "GMが考え中です。").await;
            return;
        }
        PreCheck::NoDeclarations => {
            let _ = respond_ephemeral(
                http,
                interaction,
                "宣言がまだありません。行動や発言を書いてから押してください。",
            )
            .await;
            return;
        }
        PreCheck::Go(declarations, check_results) => (declarations, check_results),
    };
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await;
    let channel = interaction.channel_id;
    let outcome = {
        let session_snapshot = session_lock.lock().unwrap().clone();
        resolve_turn(data, &session_snapshot, declarations, check_results).await
    };
    let mut ended = false;
    let mut epilogue: Option<String> = None;
    let text = {
        let mut session = session_lock.lock().unwrap();
        session.round += 1;
        let applied = session.apply_deltas(&outcome.deltas);
        let reveal_ids: Vec<String> = outcome
            .reveals
            .iter()
            .filter_map(|value| value.as_str().map(|s| s.to_string()))
            .collect();
        let revealed = session.reveal(&reveal_ids);
        let pending = session.set_pending_checks(&outcome.check_requests);
        let mut parts: Vec<String> = vec![outcome.narration.clone()];
        for line in &outcome.npc_lines {
            let name = line
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let text = line
                .get("line")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            parts.push(format!("**{name}**: {text}"));
        }
        for text in &revealed {
            parts.push(format!("🔎 {text}"));
        }
        for line in &applied {
            parts.push(format!("・{line}"));
        }
        if !pending.is_empty() {
            let items = pending
                .iter()
                .map(|check| format!("<@{}> {}（{}）", check.user_id, check.skill, check.reason))
                .collect::<Vec<_>>()
                .join("、");
            parts.push(format!(
                "🎲 判定: {items} — 対象者は「判定を振る」を押してください"
            ));
        }
        let narration_head: String = outcome.narration.chars().take(120).collect();
        session.log.push(narration_head);
        session.resolving = false;
        if outcome.ended {
            session.phase = Phase::Ended;
            ended = true;
            epilogue = outcome
                .epilogue
                .as_ref()
                .and_then(|value| value.as_str().map(|s| s.to_string()));
        }
        parts.join("\n")
    };
    let _ = channel
        .send_message(http, CreateMessage::new().content(text))
        .await;
    let snapshot = session_lock.lock().unwrap().clone();
    if ended {
        let text = epilogue.unwrap_or_else(|| "セッションは終了しました。".to_string());
        let _ = channel
            .send_message(http, CreateMessage::new().content(text))
            .await;
        clear_session(data, &snapshot);
        data.trpg_sessions
            .lock()
            .unwrap()
            .remove(&session_key(&snapshot));
    } else {
        send_gm_panel(http, &snapshot).await;
        let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
        save_session(data, &snapshot, guild_id);
    }
    let _ = interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .content("進行しました。")
                .ephemeral(true),
        )
        .await;
}

// ---------------------------------------------------------------------------
// 宣言収集・復旧
// ---------------------------------------------------------------------------

/// メッセージを宣言として取り込む（main.rs の Message 分岐から）。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) -> bool {
    let Some(session_lock) = find_session(data, msg.channel_id.get()) else {
        return false;
    };
    let mut session = session_lock.lock().unwrap();
    if session.add_declaration(msg.author.id.get() as i64, &msg.content) {
        let _ = ctx;
        true
    } else {
        false
    }
}

/// 起動時のセッション復旧（Python 版 _restore_sessions）。
pub async fn restore_sessions(http: &serenity::Context, data: &Data) {
    let snapshot = data.game_restore.lock().unwrap().state().clone();
    let Some(Json::Obj(entries)) = snapshot.get(GAME_ID).cloned() else {
        return;
    };
    for (key, entry) in entries {
        let Some(state) = entry.get("state").cloned() else {
            continue;
        };
        let trpg_state = to_trpg(&state);
        let phase = trpg_state
            .get("phase")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let pack_id = trpg_state
            .get("pack_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let restored = if phase == "playing" {
            TrpgSession::from_json(&trpg_state, get_pack(&pack_id))
        } else {
            None
        };
        match restored {
            Some(session) => {
                let session_key_value = session_key(&session);
                let session = Arc::new(Mutex::new(session));
                data.trpg_sessions
                    .lock()
                    .unwrap()
                    .insert(session_key_value, session);
                let snapshot_session = data
                    .trpg_sessions
                    .lock()
                    .unwrap()
                    .get(&session_key_value)
                    .unwrap()
                    .lock()
                    .unwrap()
                    .clone();
                let _ = ChannelId::new(session_key_value)
                    .send_message(
                        http,
                        CreateMessage::new().content("Bot の再起動からセッションを復旧しました。"),
                    )
                    .await;
                send_gm_panel(http, &snapshot_session).await;
            }
            None => {
                board::clear_session(&data.restore_ctx(), GAME_ID, key.parse().unwrap_or(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_converters_round_trip() {
        let value = Json::Obj(vec![
            ("a".to_string(), Json::Int(3)),
            (
                "b".to_string(),
                Json::Arr(vec![Json::Str("x".to_string()), Json::Bool(true)]),
            ),
        ]);
        let trpg = to_trpg(&value);
        assert_eq!(to_support(&trpg), value);
        assert!(crate::logic::game::trpg::json::dump_json(&trpg).contains("\"a\": 3"));
    }

    #[test]
    fn character_store_round_trip_via_feature() {
        let dir = std::env::temp_dir().join(format!("agobot-trpg-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("trpg_characters.json");
        let mut feature = TrpgFeature::load_from(path.clone(), StdRng::seed_from_u64(9));
        let pack = get_pack("modern_mystery");
        let character = create_character("探偵", "探偵", "", pack, &[], None, &mut feature.rng);
        feature.characters.put(42, &character);
        feature.sync();
        let reloaded = TrpgFeature::load_from(path, StdRng::seed_from_u64(1));
        let loaded = reloaded
            .characters
            .get(42, "modern_mystery")
            .expect("character");
        assert_eq!(loaded.name, "探偵");
    }
}
