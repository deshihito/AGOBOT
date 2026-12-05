//! Starboard の Discord 配線。
//! 元: core/support/server_assist/features/starboard.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - raw リアクション追加/削除（キャッシュされていないメッセージでも
//!   効くよう、ペイロード相当の ID ベースで処理）を監視し、対象絵文字の
//!   数がしきい値に達したメッセージを Starboard チャンネルへ転載する。
//! - 転載の更新・取り下げ（しきい値割れ）・元メッセージ削除時の
//!   転載削除まで Python 版 _handle / on_raw_message_delete と同じ。
//! - 転載対応表は KVStore namespace `server_assist_starboard` に
//!   `{guild_id}:{message_id}` をキーとして保存する。
//!
//! Python 版との差分:
//! - serenity の ReactionAdd/Remove は raw ペイロードではなく
//!   Reaction オブジェクトで届くが、必要な ID・絵文字は揃っている。
//! - 転載 Embed の著者アイコンは display_avatar（ギルドアバター
//!   優先）で解決し、自分票の除外のためのユーザー列挙は全件行う。

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateAllowedMentions, CreateEmbed, CreateEmbedAuthor, CreateEmbedFooter,
    CreateMessage, EditMessage, Message, Reaction, ReactionType,
};

use super::is_not_found;
use crate::features::{Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::server_assist::starboard::{self, StarboardSettings};

const COLOR: u32 = 0xFFFFFF;

/// リアクション絵文字の文字列表現（Python 版 `str(payload.emoji)`）。
/// Unicode 絵文字はそのまま、カスタム絵文字は `<:name:id>` /
/// `<a:name:id>` 形式。
pub fn format_emoji(emoji: &ReactionType) -> String {
    match emoji {
        ReactionType::Unicode(value) => value.clone(),
        ReactionType::Custom { animated, id, name } => {
            let name = name.as_deref().unwrap_or_default();
            if *animated {
                format!("<a:{name}:{id}>")
            } else {
                format!("<:{name}:{id}>")
            }
        }
        _ => String::new(),
    }
}

/// 転載先での動きの決定（Python 版 _handle_locked の分岐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardAction {
    /// 何もしない（しきい値未満で転載も無い）。
    None,
    /// 転載を取り下げる（しきい値未満だが転載がある）。
    Delete,
    /// 既存の転載を更新する。
    Update,
    /// 新規に転載する。
    Post,
}

pub fn board_action(count: i64, threshold: i64, has_entry: bool) -> BoardAction {
    if count < threshold {
        if has_entry {
            BoardAction::Delete
        } else {
            BoardAction::None
        }
    } else if has_entry {
        BoardAction::Update
    } else {
        BoardAction::Post
    }
}

/// 転載 Embed（Python 版 build_board_embed）。表示データはロジック側。
/// avatar_url は display_avatar（ギルドアバター優先）で解決したもの。
pub fn board_create_embed(
    message: &Message,
    channel_name: &str,
    count: i64,
    emoji: &str,
    avatar_url: Option<&str>,
) -> CreateEmbed {
    let attachments: Vec<(String, String)> = message
        .attachments
        .iter()
        .map(|a| (a.content_type.clone().unwrap_or_default(), a.url.clone()))
        .collect();
    let data = starboard::board_embed(
        &message.content,
        Some(message.author.display_name()),
        Some(&message.author.name),
        avatar_url,
        channel_name,
        Some(&message.link()),
        &attachments,
        count,
        emoji,
    );
    let mut author = CreateEmbedAuthor::new(data.author_name);
    if let Some(icon) = data.author_icon {
        author = author.icon_url(icon);
    }
    let mut embed = CreateEmbed::new()
        .description(data.description)
        .color(COLOR)
        .author(author)
        .footer(CreateEmbedFooter::new(data.footer))
        .timestamp(message.timestamp);
    if let Some(source) = data.source_field {
        embed = embed.field("元メッセージ", source, false);
    }
    if let Some(image) = data.image_url {
        embed = embed.image(image);
    }
    embed
}

fn settings(data: &Data, guild_id: i64) -> StarboardSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    starboard::settings(&data.guild_settings.get_section(guild_id, starboard::KEY))
}

/// チャンネル表示名（core/channel_safety.channel_display_name、
/// fallback は starboard の指定どおり「チャンネル」）。
async fn channel_display_name(http: &serenity::Context, channel_id: ChannelId) -> String {
    let name = match channel_id.to_channel(http).await {
        Ok(serenity::Channel::Guild(channel)) => Some(channel.name.clone()),
        Ok(serenity::Channel::Private(channel)) => channel
            .recipient
            .global_name
            .clone()
            .or_else(|| Some(channel.recipient.name.clone())),
        _ => None,
    };
    match name {
        Some(name) if !name.is_empty() && name != "___hidden___" => name,
        _ => "チャンネル".to_string(),
    }
}

/// 対象絵文字のリアクション数（Python 版 _reaction_count）。
/// 自分票の除外が必要な場合はユーザーを列挙して数える。
async fn reaction_count(
    http: &serenity::Context,
    message: &Message,
    settings: &StarboardSettings,
) -> i64 {
    let reaction = message
        .reactions
        .iter()
        .find(|r| format_emoji(&r.reaction_type) == settings.emoji);
    let Some(reaction) = reaction else {
        return 0;
    };
    let total = reaction.count as i64;
    if settings.allow_self {
        return starboard::reaction_count(Some(total), true, None, None);
    }
    // 投稿者本人を除くためユーザーを全件列挙する（100件ずつ）。
    let mut ids: Vec<Option<i64>> = Vec::new();
    let mut after: Option<serenity::UserId> = None;
    let enumerated = loop {
        match message
            .reaction_users(http, reaction.reaction_type.clone(), Some(100), after)
            .await
        {
            Ok(users) => {
                let last = users.last().map(|u| u.id);
                ids.extend(users.iter().map(|u| Some(u.id.get() as i64)));
                if users.len() < 100 {
                    break true;
                }
                after = last;
            }
            Err(_) => break false,
        }
    };
    let author_id = message.author.id.get() as i64;
    if enumerated {
        starboard::reaction_count(Some(total), false, Some(author_id), Some(&ids))
    } else {
        starboard::reaction_count(Some(total), false, Some(author_id), None)
    }
}

/// Python の `int(value)` 相当（bool は 1/0、浮動小数点は切り捨て）。
fn json_int_loose(value: Option<&CommonJson>) -> Option<i64> {
    match value {
        Some(CommonJson::Int(n)) => Some(*n),
        Some(CommonJson::Bool(b)) => Some(i64::from(*b)),
        Some(CommonJson::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn entry_board_id(entry: &CommonJson) -> Option<i64> {
    json_int_loose(entry.get("board_id"))
}

fn entry_channel_id(entry: &CommonJson) -> Option<i64> {
    json_int_loose(entry.get("channel_id"))
}

async fn delete_board(http: &serenity::Context, entry: &CommonJson) {
    let (Some(channel_id), Some(board_id)) = (entry_channel_id(entry), entry_board_id(entry))
    else {
        return;
    };
    let channel = ChannelId::new(channel_id as u64);
    if let Ok(board) = channel.message(http, board_id as u64).await {
        let _ = board.delete(http).await;
    }
}

/// リアクション追加/削除の共通処理（Python 版 _handle）。
/// 追加でも削除でも、現在の総数で転載の要否を判定し直す。
pub async fn handle_reaction(
    http: &serenity::Context,
    data: &Data,
    reaction: &Reaction,
) -> Result<(), Error> {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let Some(guild_id) = reaction.guild_id else {
        return Ok(());
    };
    let guild_id_i = guild_id.get() as i64;
    let current = settings(data, guild_id_i);
    let Some(board_channel_id) = current.channel_id else {
        return Ok(());
    };
    if !current.enabled {
        return Ok(());
    }
    if format_emoji(&reaction.emoji) != current.emoji {
        return Ok(());
    }
    if reaction.channel_id.get() as i64 == board_channel_id {
        return Ok(());
    }
    let lock = data.assist.lock_for(&starboard::entry_key(
        guild_id_i,
        reaction.message_id.get() as i64,
    ));
    let _guard = lock.lock().await;
    handle_locked(http, data, reaction, &current).await
}

async fn handle_locked(
    http: &serenity::Context,
    data: &Data,
    reaction: &Reaction,
    current: &StarboardSettings,
) -> Result<(), Error> {
    let guild_id_i = reaction.guild_id.map(|g| g.get() as i64).unwrap_or(0);
    let message_id = reaction.message_id.get() as i64;
    let Ok(message) = reaction.channel_id.message(http, reaction.message_id).await else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    if !current.allow_self {
        if let Some(user_id) = reaction.user_id {
            if user_id == message.author.id {
                return Ok(());
            }
        }
    }
    let count = reaction_count(http, &message, current).await;
    let key = starboard::entry_key(guild_id_i, message_id);
    let entry = data.assist.starboard_entries.get(&key);
    let board_channel = ChannelId::new(current.channel_id.unwrap_or(0) as u64);
    match board_action(count, current.threshold, entry.is_some()) {
        BoardAction::None => Ok(()),
        BoardAction::Delete => {
            if let Some(entry) = entry {
                delete_board(http, &entry).await;
                data.assist.starboard_entries.remove(&key);
            }
            Ok(())
        }
        BoardAction::Update | BoardAction::Post => {
            let channel_name = channel_display_name(http, reaction.channel_id).await;
            // display_avatar 相当: ギルドアバター優先で解決する。
            let avatar_url = match message.guild_id {
                Some(guild_id) => guild_id
                    .member(http, message.author.id)
                    .await
                    .map(|member| member.face())
                    .ok()
                    .or_else(|| message.author.avatar_url()),
                None => message.author.avatar_url(),
            };
            let embed = board_create_embed(
                &message,
                &channel_name,
                count,
                &current.emoji,
                avatar_url.as_deref(),
            );
            if let Some(entry) = entry {
                if let Some(board_id) = entry_board_id(&entry) {
                    match board_channel
                        .edit_message(
                            http,
                            board_id as u64,
                            EditMessage::new().embed(embed.clone()),
                        )
                        .await
                    {
                        Ok(_) => {
                            let mut entry = entry;
                            set_count(&mut entry, count);
                            data.assist.starboard_entries.put(&key, entry);
                            return Ok(());
                        }
                        Err(error) if is_not_found(&error) => {
                            // 転載が消えている場合は対応表を外して新規投稿へ
                            data.assist.starboard_entries.remove(&key);
                        }
                        Err(error) => {
                            tracing::error!(
                                "Starboardの転載を更新できませんでした: guild={guild_id_i} message={message_id}: {error}"
                            );
                            return Ok(());
                        }
                    }
                }
            }
            match board_channel
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(embed)
                        .allowed_mentions(CreateAllowedMentions::new()),
                )
                .await
            {
                Ok(board) => {
                    let entry = CommonJson::Obj(vec![
                        ("board_id".into(), CommonJson::Int(board.id.get() as i64)),
                        (
                            "channel_id".into(),
                            CommonJson::Int(current.channel_id.unwrap_or(0)),
                        ),
                        ("count".into(), CommonJson::Int(count)),
                    ]);
                    data.assist.starboard_entries.put(&key, entry);
                }
                Err(error) => {
                    tracing::error!(
                        "Starboardへ転載できませんでした: guild={guild_id_i} message={message_id}: {error}"
                    );
                }
            }
            Ok(())
        }
    }
}

fn set_count(entry: &mut CommonJson, count: i64) {
    if let CommonJson::Obj(pairs) = entry {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == "count") {
            slot.1 = CommonJson::Int(count);
        } else {
            pairs.push(("count".into(), CommonJson::Int(count)));
        }
    }
}

/// 元メッセージの削除（Python 版 on_raw_message_delete）。
/// 転載があれば一緒に消す。
pub async fn handle_message_delete(
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
    message_id: u64,
) -> Result<(), Error> {
    let key = starboard::entry_key(guild_id as i64, message_id as i64);
    let Some(entry) = data.assist.starboard_entries.get(&key) else {
        return Ok(());
    };
    delete_board(http, &entry).await;
    data.assist.starboard_entries.remove(&key);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serenity::{EmojiId, ReactionType};

    #[test]
    fn format_emoji_matches_python_str() {
        assert_eq!(format_emoji(&ReactionType::Unicode("⭐".into())), "⭐");
        let custom = ReactionType::Custom {
            animated: false,
            id: EmojiId::new(123),
            name: Some("star".into()),
        };
        assert_eq!(format_emoji(&custom), "<:star:123>");
        let animated = ReactionType::Custom {
            animated: true,
            id: EmojiId::new(45),
            name: Some("dance".into()),
        };
        assert_eq!(format_emoji(&animated), "<a:dance:45>");
    }

    #[test]
    fn board_action_thresholds() {
        assert_eq!(board_action(2, 3, false), BoardAction::None);
        assert_eq!(board_action(2, 3, true), BoardAction::Delete);
        assert_eq!(board_action(3, 3, false), BoardAction::Post);
        assert_eq!(board_action(5, 3, true), BoardAction::Update);
        assert_eq!(board_action(0, 1, true), BoardAction::Delete);
    }

    #[test]
    fn entry_fields_read_loose_ints() {
        let entry = CommonJson::Obj(vec![
            ("board_id".into(), CommonJson::Int(10)),
            ("channel_id".into(), CommonJson::Bool(true)),
        ]);
        assert_eq!(entry_board_id(&entry), Some(10));
        assert_eq!(entry_channel_id(&entry), Some(1));
        let empty = CommonJson::Obj(vec![]);
        assert_eq!(entry_board_id(&empty), None);
    }
}
