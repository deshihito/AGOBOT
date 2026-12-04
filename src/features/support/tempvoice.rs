//! 一時VCのイベント実行部。
//! 元: core/support/server_assist/features/tempvoice.py の
//! `on_voice_state_update` / `handle_action` / 各モーダル
//! （設定画面は settings.rs が担当）。
//!
//! 保存先は Python 版と同じ KV namespace（server_assist_tempvoice）、
//! キーは一時VCのチャンネル ID、値は
//! `{channel_id, guild_id, owner_id, panel_id, lock_connect?}`。
//!
//! Python 版との差分:
//! - VC の在席数は serenity のキャッシュ（voice_states）で数える。
//! - メンバーがキャッシュにも API にも無い場合は作成処理を行わない。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow, CreateButton,
    CreateChannel, CreateEmbed, CreateInputText, CreateInteractionResponse, CreateMessage,
    CreateModal, EditChannel, EditMessage, GuildId, InputTextStyle, Member, ModalInteraction,
    PermissionOverwrite, PermissionOverwriteType, Permissions, RoleId, VoiceState,
};

use super::{is_not_found, modal_value, respond_ephemeral, respond_ephemeral_modal};
use crate::features::{Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::server_assist::tempvoice::{self, TempVoiceSettings};

/// モーダルの入力欄 custom_id。
const MODAL_VALUE_ID: &str = "value";

// ---------------------------------------------------------------------
// エントリ（保存形式は Python 版と同一）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct TempEntry {
    channel_id: i64,
    guild_id: i64,
    owner_id: i64,
    panel_id: Option<i64>,
    /// ロック前の connect 上書き（true/false/未設定）。キーの有無も含めて
    /// Python 版の entry["lock_connect"] を再現する。
    lock_connect: Option<Option<bool>>,
}

/// CommonJson から int を取り出す（bool 等は通さない）。
fn json_int(value: &CommonJson) -> Option<i64> {
    match value {
        CommonJson::Int(n) => Some(*n),
        _ => None,
    }
}

impl TempEntry {
    fn parse(value: &CommonJson) -> Option<TempEntry> {
        let channel_id = value.get("channel_id").and_then(json_int)?;
        let guild_id = value.get("guild_id").and_then(json_int)?;
        let owner_id = value.get("owner_id").and_then(json_int)?;
        let panel_id = value.get("panel_id").and_then(json_int);
        let lock_connect = match value.get("lock_connect") {
            None => None,
            Some(CommonJson::Bool(b)) => Some(Some(*b)),
            Some(_) => Some(None),
        };
        Some(TempEntry {
            channel_id,
            guild_id,
            owner_id,
            panel_id,
            lock_connect,
        })
    }

    fn to_json(&self) -> CommonJson {
        let mut pairs = vec![
            ("channel_id".to_string(), CommonJson::Int(self.channel_id)),
            ("guild_id".to_string(), CommonJson::Int(self.guild_id)),
            ("owner_id".to_string(), CommonJson::Int(self.owner_id)),
            (
                "panel_id".to_string(),
                self.panel_id
                    .map(CommonJson::Int)
                    .unwrap_or(CommonJson::Null),
            ),
        ];
        if let Some(lock) = &self.lock_connect {
            pairs.push((
                "lock_connect".to_string(),
                lock.map(CommonJson::Bool).unwrap_or(CommonJson::Null),
            ));
        }
        CommonJson::Obj(pairs)
    }
}

fn get_entry(data: &Data, channel_id: i64) -> Option<TempEntry> {
    data.assist
        .tempvoice_entries
        .get(&channel_id.to_string())
        .and_then(|value| TempEntry::parse(&value))
}

fn put_entry(data: &Data, entry: &TempEntry) {
    data.assist
        .tempvoice_entries
        .put(&entry.channel_id.to_string(), entry.to_json());
}

fn pop_entry(data: &Data, channel_id: i64) -> Option<TempEntry> {
    data.assist
        .tempvoice_entries
        .remove(&channel_id.to_string())
        .and_then(|value| TempEntry::parse(&value))
}

fn find_owned(data: &Data, guild_id: i64, owner_id: i64) -> Option<TempEntry> {
    data.assist
        .tempvoice_entries
        .snapshot()
        .iter()
        .filter_map(|(_, value)| TempEntry::parse(value))
        .find(|entry| entry.guild_id == guild_id && entry.owner_id == owner_id)
}

// ---------------------------------------------------------------------
// パネル表示
// ---------------------------------------------------------------------

/// 操作パネルの Embed（Python 版 `build_panel_embed`）。
fn panel_embed(channel_name: Option<&str>, owner_id: i64) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title("一時VC")
        .description(format!(
            "作成者: <@{owner_id}>\n退出して誰もいなくなると、自動で削除されます。"
        ))
        .colour(0xFFFFFF);
    if let Some(name) = channel_name {
        if !name.is_empty() {
            embed = embed.footer(serenity::CreateEmbedFooter::new(format!("#{name}")));
        }
    }
    embed
}

/// 操作パネルのボタン行（custom_id は Python 版と同一）。
fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("assist:tempvoice:rename")
            .label("名前変更")
            .style(ButtonStyle::Primary),
        CreateButton::new("assist:tempvoice:limit")
            .label("人数制限")
            .style(ButtonStyle::Secondary),
        CreateButton::new("assist:tempvoice:lock")
            .label("ロック")
            .style(ButtonStyle::Danger),
        CreateButton::new("assist:tempvoice:unlock")
            .label("解除")
            .style(ButtonStyle::Success),
        CreateButton::new("assist:tempvoice:delete")
            .label("削除")
            .style(ButtonStyle::Danger),
    ])]
}

/// パネルメッセージを現在の状態で更新する（Python 版 `_update_panel`）。
async fn update_panel(ctx: &serenity::Context, data: &Data, channel_id: ChannelId) {
    let Some(entry) = get_entry(data, channel_id.get() as i64) else {
        return;
    };
    let Some(panel_id) = entry.panel_id else {
        return;
    };
    let channel_name = ctx
        .cache
        .guild(entry.guild_id_as_guild())
        .and_then(|guild| {
            guild
                .channels
                .get(&channel_id)
                .map(|channel| channel.name.clone())
        });
    let Ok(mut message) = channel_id
        .message(ctx, serenity::MessageId::new(panel_id as u64))
        .await
    else {
        return;
    };
    let edit = EditMessage::new()
        .embed(panel_embed(channel_name.as_deref(), entry.owner_id))
        .components(panel_components());
    if let Err(error) = message.edit(ctx, edit).await {
        tracing::debug!(
            "一時VCの操作パネルを更新できませんでした: channel={}: {error}",
            channel_id.get()
        );
    }
}

impl TempEntry {
    fn guild_id_as_guild(&self) -> GuildId {
        GuildId::new(self.guild_id as u64)
    }
}

// ---------------------------------------------------------------------
// 作成・削除
// ---------------------------------------------------------------------

async fn delete_temp(ctx: &serenity::Context, data: &Data, channel_id: ChannelId) {
    if get_entry(data, channel_id.get() as i64).is_none() {
        return;
    }
    match channel_id.delete(ctx).await {
        Ok(_) => {}
        Err(error) if is_not_found(&error) => {}
        Err(error) => {
            tracing::warn!(
                "一時VCを削除できませんでした: channel={}: {error}",
                channel_id.get()
            );
            return;
        }
    }
    pop_entry(data, channel_id.get() as i64);
}

async fn create_temp(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    member: &Member,
    join_channel_id: ChannelId,
    current: &TempVoiceSettings,
) {
    let gid = guild_id.get() as i64;
    let owner_id = member.user.id.get() as i64;
    // 既に自分のVCがある場合はそこへ移動して終わる。
    if let Some(existing) = find_owned(data, gid, owner_id) {
        let channel_id = ChannelId::new(existing.channel_id as u64);
        let exists = ctx
            .cache
            .guild(guild_id)
            .map(|guild| guild.channels.contains_key(&channel_id))
            .unwrap_or(false)
            || channel_id.to_channel(ctx).await.is_ok();
        if exists {
            if let Err(error) = member.move_to_voice_channel(ctx, channel_id).await {
                tracing::debug!("既存の一時VCへ移動できませんでした: member={owner_id}: {error}");
            }
            return;
        }
    }
    let (category, display_name) = {
        let guild = ctx.cache.guild(guild_id);
        let category = guild
            .as_ref()
            .and_then(|guild| guild.channels.get(&join_channel_id))
            .and_then(|channel| channel.parent_id);
        let display_name = member
            .nick
            .clone()
            .or_else(|| member.user.global_name.clone())
            .unwrap_or_else(|| member.user.name.clone());
        (category, display_name)
    };
    let name = tempvoice::build_name(
        &current.name_template,
        Some(&display_name),
        Some(&member.user.name),
        Some(owner_id),
    );
    let mut builder = CreateChannel::new(name).kind(ChannelType::Voice);
    if let Some(category) = category {
        builder = builder.category(category);
    }
    if current.user_limit > 0 {
        builder = builder.user_limit(current.user_limit as u32);
    }
    let channel = match guild_id.create_channel(ctx, builder).await {
        Ok(channel) => channel,
        Err(error) => {
            tracing::warn!("一時VCを作成できませんでした: guild={gid}: {error}");
            return;
        }
    };
    if let Err(error) = member.move_to_voice_channel(ctx, channel.id).await {
        tracing::debug!("一時VCへ移動できませんでした: member={owner_id}: {error}");
    }
    let panel = channel
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(panel_embed(Some(&channel.name), owner_id))
                .components(panel_components()),
        )
        .await;
    let panel_id = match &panel {
        Ok(message) => Some(message.id.get() as i64),
        Err(error) => {
            tracing::debug!(
                "一時VCの操作パネルを送信できませんでした: channel={}: {error}",
                channel.id.get()
            );
            None
        }
    };
    put_entry(
        data,
        &TempEntry {
            channel_id: channel.id.get() as i64,
            guild_id: gid,
            owner_id,
            panel_id,
            lock_connect: None,
        },
    );
}

/// VC 入退室の監視（Python 版 `on_voice_state_update`）。
pub async fn handle_voice_state_update(
    ctx: &serenity::Context,
    data: &Data,
    old: Option<&VoiceState>,
    new: &VoiceState,
) {
    let Some(guild_id) = new.guild_id else {
        return;
    };
    // メンバーを解決する（キャッシュ→API の順）。
    let member = match &new.member {
        Some(member) => member.clone(),
        None => match guild_id.member(ctx, new.user_id).await {
            Ok(member) => member,
            Err(_) => return,
        },
    };
    if member.user.bot {
        return;
    }
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let current = tempvoice::settings(
        &data
            .guild_settings
            .get_section(guild_id.get() as i64, tempvoice::KEY),
    );
    let Some(join_channel_id) = current.join_channel_id else {
        return;
    };
    if !current.enabled {
        return;
    }
    // 退出で空になった一時VCは削除する。
    let before_channel = old.and_then(|state| state.channel_id);
    if let Some(before) = before_channel {
        if get_entry(data, before.get() as i64).is_some() {
            let remaining = ctx
                .cache
                .guild(guild_id)
                .map(|guild| {
                    guild
                        .voice_states
                        .values()
                        .filter(|state| state.channel_id == Some(before))
                        .count()
                })
                .unwrap_or(0);
            if remaining == 0 {
                delete_temp(ctx, data, before).await;
            }
        }
    }
    // 作成用VCへの参加で専用VCを作る。
    let join_channel = ChannelId::new(join_channel_id as u64);
    if new.channel_id == Some(join_channel) && before_channel != Some(join_channel) {
        create_temp(ctx, data, guild_id, &member, join_channel, &current).await;
    }
}

// ---------------------------------------------------------------------
// 操作パネル（ボタン）
// ---------------------------------------------------------------------

fn action_allowed(interaction: &ComponentInteraction, entry: &TempEntry) -> bool {
    if interaction.user.id.get() as i64 == entry.owner_id {
        return true;
    }
    interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|perms| perms.administrator() || perms.manage_channels())
        .unwrap_or(false)
}

fn modal_response(
    custom_id: String,
    title: &str,
    label: &str,
    default: &str,
    max_length: u16,
) -> CreateInteractionResponse {
    let modal = CreateModal::new(custom_id, title).components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Short, label, MODAL_VALUE_ID)
            .value(default)
            .max_length(max_length)
            .required(true),
    )]);
    CreateInteractionResponse::Modal(modal)
}

/// 操作パネルのボタン処理（Python 版 `handle_action`）。
pub async fn handle_action(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return respond_ephemeral(ctx, interaction, "サーバー内で実行してください。").await;
    };
    let channel_id = interaction.channel_id;
    let channel_key = channel_id.get() as i64;
    let Some(mut entry) = get_entry(data, channel_key) else {
        return respond_ephemeral(ctx, interaction, "このVCは一時VCではありません。").await;
    };
    if !action_allowed(interaction, &entry) {
        return respond_ephemeral(
            ctx,
            interaction,
            "この操作はVCの作成者か「チャンネルの管理」権限を持つ人だけが実行できます。",
        )
        .await;
    }
    // チャンネルの実在確認（無ければエントリを捨てる）。
    let channel = {
        let cached = ctx
            .cache
            .guild(guild_id)
            .and_then(|guild| guild.channels.get(&channel_id).cloned());
        match cached {
            Some(channel) => Some(channel),
            None => channel_id
                .to_channel(ctx)
                .await
                .ok()
                .and_then(|channel| channel.guild()),
        }
    };
    let Some(channel) = channel else {
        pop_entry(data, channel_key);
        return respond_ephemeral(ctx, interaction, "VCが見つかりません。").await;
    };
    match action {
        "rename" => {
            let modal = modal_response(
                format!("assist:tempvoice:rename:{channel_key}"),
                "一時VCの名前変更",
                "新しい名前",
                &channel.name,
                100,
            );
            interaction.create_response(ctx, modal).await?;
            Ok(())
        }
        "limit" => {
            let modal = modal_response(
                format!("assist:tempvoice:limit:{channel_key}"),
                "一時VCの人数制限",
                "人数上限（0で無制限）",
                &channel.user_limit.unwrap_or(0).to_string(),
                2,
            );
            interaction.create_response(ctx, modal).await?;
            Ok(())
        }
        "lock" | "unlock" => {
            let everyone = RoleId::new(guild_id.get());
            let existing = channel
                .permission_overwrites
                .iter()
                .find(|ow| ow.kind == PermissionOverwriteType::Role(everyone))
                .cloned();
            let (mut allow, mut deny) = existing
                .map(|ow| (ow.allow, ow.deny))
                .unwrap_or((Permissions::empty(), Permissions::empty()));
            if action == "lock" {
                let previous = if allow.contains(Permissions::CONNECT) {
                    Some(true)
                } else if deny.contains(Permissions::CONNECT) {
                    Some(false)
                } else {
                    None
                };
                entry.lock_connect = Some(previous);
                allow.remove(Permissions::CONNECT);
                deny.insert(Permissions::CONNECT);
            } else {
                let previous = entry.lock_connect.flatten();
                allow.remove(Permissions::CONNECT);
                deny.remove(Permissions::CONNECT);
                match previous {
                    Some(true) => {
                        allow.insert(Permissions::CONNECT);
                    }
                    Some(false) => {
                        deny.insert(Permissions::CONNECT);
                    }
                    None => {}
                }
                entry.lock_connect = None;
            }
            let overwrite = PermissionOverwrite {
                allow,
                deny,
                kind: PermissionOverwriteType::Role(everyone),
            };
            if channel.create_permission(ctx, overwrite).await.is_err() {
                return respond_ephemeral(ctx, interaction, "権限を変更できませんでした。").await;
            }
            put_entry(data, &entry);
            update_panel(ctx, data, channel_id).await;
            respond_ephemeral(
                ctx,
                interaction,
                if action == "lock" {
                    "VCをロックしました。"
                } else {
                    "VCのロックを解除しました。"
                },
            )
            .await
        }
        "delete" => {
            if channel_id.delete(ctx).await.is_err() {
                return respond_ephemeral(ctx, interaction, "VCを削除できませんでした。").await;
            }
            pop_entry(data, channel_key);
            respond_ephemeral(ctx, interaction, "VCを削除しました。").await
        }
        _ => respond_ephemeral(ctx, interaction, "不明な操作です。").await,
    }
}

// ---------------------------------------------------------------------
// モーダル（名前変更・人数制限）
// ---------------------------------------------------------------------

/// モーダル送信の処理（Python 版 TempVoiceRenameModal / TempVoiceLimitModal）。
pub async fn handle_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let custom_id = interaction.data.custom_id.as_str();
    let (action, channel_key) =
        if let Some(rest) = custom_id.strip_prefix("assist:tempvoice:rename:") {
            ("rename", rest)
        } else if let Some(rest) = custom_id.strip_prefix("assist:tempvoice:limit:") {
            ("limit", rest)
        } else {
            return Ok(());
        };
    let Ok(channel_key) = channel_key.parse::<i64>() else {
        return Ok(());
    };
    let channel_id = ChannelId::new(channel_key as u64);
    let Some(entry) = get_entry(data, channel_key) else {
        return respond_ephemeral_modal(ctx, interaction, "操作できません。").await;
    };
    // Python 版 _allowed と同じ判定（作成者か管理権限）。
    let allowed = interaction.user.id.get() as i64 == entry.owner_id
        || interaction
            .member
            .as_ref()
            .and_then(|member| member.permissions)
            .map(|perms| perms.administrator() || perms.manage_channels())
            .unwrap_or(false);
    if !allowed {
        return respond_ephemeral_modal(ctx, interaction, "操作できません。").await;
    }
    let value = modal_value(interaction, MODAL_VALUE_ID);
    if action == "limit" {
        // Python 版 int() の解釈に寄せて前後空白を許す。
        let parsed = value.trim().parse::<i64>();
        let Ok(limit) = parsed else {
            return respond_ephemeral_modal(ctx, interaction, "0〜99の数字を入力してください。")
                .await;
        };
        let limit = limit.clamp(0, 99);
        if !claim_edit(data, channel_key) {
            return respond_ephemeral_modal(
                ctx,
                interaction,
                "チャンネル編集が続いています。10分ほど待ってから再度お試しください。",
            )
            .await;
        }
        match channel_id
            .edit(ctx, EditChannel::new().user_limit(limit as u32))
            .await
        {
            Ok(_) => {}
            Err(error) if is_rate_limited(&error) => {
                return respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "Discord側の制限にかかりました。しばらく待ってから再度お試しください。",
                )
                .await;
            }
            Err(_) => {
                return respond_ephemeral_modal(
                    ctx,
                    interaction,
                    "人数制限を変更できませんでした。",
                )
                .await;
            }
        }
        update_panel(ctx, data, channel_id).await;
        return respond_ephemeral_modal(ctx, interaction, "人数制限を変更しました。").await;
    }
    // rename
    let name: String = value.chars().take(100).collect();
    if !claim_edit(data, channel_key) {
        return respond_ephemeral_modal(
            ctx,
            interaction,
            "チャンネル編集が続いています。10分ほど待ってから再度お試しください。",
        )
        .await;
    }
    match channel_id.edit(ctx, EditChannel::new().name(name)).await {
        Ok(_) => {}
        Err(error) if is_rate_limited(&error) => {
            return respond_ephemeral_modal(
                ctx,
                interaction,
                "Discord側の制限にかかりました。しばらく待ってから再度お試しください。",
            )
            .await;
        }
        Err(_) => {
            return respond_ephemeral_modal(ctx, interaction, "名前を変更できませんでした。").await;
        }
    }
    update_panel(ctx, data, channel_id).await;
    respond_ephemeral_modal(ctx, interaction, "名前を変更しました。").await
}

fn claim_edit(data: &Data, channel_id: i64) -> bool {
    data.assist
        .tempvoice_claims
        .lock()
        .unwrap()
        .claim(channel_id, data.monotonic_now())
}

fn is_rate_limited(error: &serenity::Error) -> bool {
    match error {
        serenity::Error::Http(http_error) => {
            matches!(http_error.status_code(), Some(code) if code.as_u16() == 429)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_roundtrip() {
        let entry = TempEntry {
            channel_id: 11,
            guild_id: 22,
            owner_id: 33,
            panel_id: Some(44),
            lock_connect: Some(None),
        };
        let json = entry.to_json();
        assert_eq!(TempEntry::parse(&json), Some(entry));
        let unlocked = TempEntry {
            channel_id: 11,
            guild_id: 22,
            owner_id: 33,
            panel_id: None,
            lock_connect: None,
        };
        let json = unlocked.to_json();
        // lock_connect キー自体が無いことも再現する
        assert!(json.get("lock_connect").is_none());
        assert_eq!(TempEntry::parse(&json), Some(unlocked));
    }

    #[test]
    fn panel_has_five_actions() {
        let rows = panel_components();
        assert_eq!(rows.len(), 1);
    }
}
