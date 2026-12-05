//! 「コメントガチャ」の Discord 配線。
//! 元: src/core/general/commentgacha/cog.py（CommentGachaCog）+
//! src/core/general/commentgacha/settings.py（ギルド設定）
//!
//! トリガー発言を見たら、そのチャンネル（または末尾指定のチャンネル）
//! の過去発言から1件をカーソル抽選で引き、元の投稿者の名前と
//! アバターを付けた Webhook で発動チャンネルへ再投稿する。
//! 設定は原本どおりギルド設定の "commentgacha" セクション
//! （data.guild_settings 経由、未設定は有効・クールダウン1秒・
//! ブラックリストなし）。
//!
//! 既知の差分 / TODO:
//! - クールダウンとチャンネル別ロックは原本では Cog の dict。Data に
//!   フィールドが無いためプロセス内 static で保持する。
//! - 窓（DRAW_WINDOW 件）は after 取得の集合が原本
//!   history(oldest_first=True) と一致することを discord.py の
//!   実装で確認済みで、並び順だけ古い順へ直して使う。窓が空のときの
//!   最古発言フォールバックは before ページングで再現する
//!   （原本どおり小さいチャンネル前提で、ページングは100回で打ち切る）。
//! - Webhook は原本同様チャンネルごとに名前で引く／無ければ作り、
//!   インスタンス内キャッシュは持たない（zeta.rs と同型）。
//! - アバターは原本 display_avatar 相当（ギルドアバター優先、
//!   キャッシュのメンバー情報から解決する）。
//! - ギルド内チャンネル名の解決はキャッシュの guild.channels /
//!   guild.threads を使い、キャッシュに無い場合は API で引く。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ChannelId, ChannelType, CreateAllowedMentions, CreateAttachment, CreateWebhook, ExecuteWebhook,
    GetMessages, Message, MessageId,
};

use crate::features::{Data, Error};
use crate::logic::general::commentgacha as logic;
use crate::logic::general::optout::{self, RawFlag, FEATURE_COMMENTGACHA, OPTOUT_NAMESPACE};
use crate::logic::support::command_control::COMMENTGACHA_ACTION_ID;
use crate::logic::support::common::Json as SupportJson;
use crate::shared::kv::KvStore;

/// チャンネル別状態（原本 _last_drawn / _locks）。
struct ChannelState {
    last_drawn: Mutex<HashMap<u64, f64>>,
    locks: Mutex<HashMap<u64, Arc<tokio::sync::Mutex<()>>>>,
}

fn channel_state() -> &'static ChannelState {
    static STATE: OnceLock<ChannelState> = OnceLock::new();
    STATE.get_or_init(|| ChannelState {
        last_drawn: Mutex::new(HashMap::new()),
        locks: Mutex::new(HashMap::new()),
    })
}

fn channel_lock(channel_id: u64) -> Arc<tokio::sync::Mutex<()>> {
    channel_state()
        .locks
        .lock()
        .unwrap()
        .entry(channel_id)
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

// ---------------------------------------------------------------------
// 設定（ギルド設定 "commentgacha" セクション）
// ---------------------------------------------------------------------

/// support 側 Json を commentgacha ロジック側 Json へ変換する
/// （ai.rs の convert_json と同型）。
fn to_logic_json(value: &SupportJson) -> logic::Json {
    match value {
        SupportJson::Null => logic::Json::Null,
        SupportJson::Bool(b) => logic::Json::Bool(*b),
        SupportJson::Int(n) => logic::Json::Int(*n),
        SupportJson::Num(n) => logic::Json::Num(*n),
        SupportJson::Str(s) => logic::Json::Str(s.clone()),
        SupportJson::Arr(items) => logic::Json::Arr(items.iter().map(to_logic_json).collect()),
        SupportJson::Obj(pairs) => logic::Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_logic_json(v)))
                .collect(),
        ),
    }
}

/// ギルド設定から検証済み設定を読む（原本 fetch_settings。
/// 読み取りはフェイルオープンで、失敗しても既定値で続ける）。
pub fn load_settings(data: &Data, guild_id: i64) -> logic::CommentGachaSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let raw = data
        .guild_settings
        .get_raw_section(guild_id, logic::SECTION);
    logic::normalize_settings(Some(&to_logic_json(&raw)))
}

/// BOT fixer のコマンド制限（原本 command_control.guard_message）。
/// モード判定＋レート制限＋管理者バイパスのフル判定を共通ガードへ委譲する。
fn guard_allows(ctx: &serenity::Context, data: &Data, message: &Message) -> bool {
    let member = message
        .guild_id
        .and_then(|gid| ctx.cache.guild(gid))
        .and_then(|guild| guild.members.get(&message.author.id).cloned());
    crate::features::support::guard::guard_message(
        data,
        message.guild_id.map(|gid| gid.get() as i64),
        message.author.id.get(),
        member.as_ref(),
        COMMENTGACHA_ACTION_ID,
    )
}

/// ユーザーが feature をオプトアウトしているか（imakita と同型）。
fn opted_out(user_id: u64, feature: &str) -> bool {
    let store = KvStore::new(OPTOUT_NAMESPACE);
    let map = store.load_local();
    let Some(raw) = map.get(&user_id.to_string()) else {
        return false;
    };
    let flags: Vec<(String, RawFlag)> = match raw {
        SupportJson::Obj(pairs) => pairs
            .iter()
            .map(|(key, value)| {
                let flag = match value {
                    SupportJson::Bool(true) => RawFlag::True,
                    SupportJson::Bool(false) => RawFlag::False,
                    _ => RawFlag::Other,
                };
                (key.clone(), flag)
            })
            .collect(),
        _ => Vec::new(),
    };
    optout::is_opted_out(Some(user_id as i64), feature, &flags)
}

// ---------------------------------------------------------------------
// 抽選（原本 draw_random_message）
// ---------------------------------------------------------------------

fn candidate_of(message: &Message) -> logic::CandidateMessage {
    logic::CandidateMessage {
        id: message.id.get(),
        author: Some((message.author.id.get(), message.author.bot)),
        webhook_id: message.webhook_id.map(|id| id.get()),
        message_type: Some(match message.kind {
            serenity::MessageType::Regular => logic::MESSAGE_TYPE_DEFAULT,
            serenity::MessageType::InlineReply => logic::MESSAGE_TYPE_REPLY,
            _ => -1,
        }),
        content: message.content.clone(),
        has_attachments: !message.attachments.is_empty(),
    }
}

fn is_eligible(message: &Message, exclude_id: u64) -> bool {
    logic::is_eligible(&candidate_of(message), exclude_id, |uid| {
        opted_out(uid, FEATURE_COMMENTGACHA)
    })
}

/// チャンネルの最古発言（フォールバック用）。before ページングで
/// 末尾まで辿る（100ページで打ち切り）。
async fn oldest_message(ctx: &serenity::Context, channel_id: ChannelId) -> Option<Message> {
    let mut before: Option<MessageId> = None;
    let mut oldest: Option<Message> = None;
    for _ in 0..100 {
        let mut builder = GetMessages::new().limit(100);
        if let Some(cursor) = before {
            builder = builder.before(cursor);
        }
        let page = channel_id.messages(ctx, builder).await.ok()?;
        let Some(last) = page.last().cloned() else {
            break;
        };
        let page_len = page.len();
        before = Some(last.id);
        oldest = Some(last);
        if page_len < 100 {
            break;
        }
    }
    oldest
}

/// ピボットの直後 DRAW_WINDOW 件（古い側から）を取る。
/// Discord の after 取得は「ピボットより大きい最小の N 件」を新しい順で
/// 返す（discord.py の _after_strategy が data[0]＝ページ内最新 ID を
/// 次カーソルにする設計からも裏付けられる）。したがって単発の
/// after 取得で原本 history(limit=50, after=pivot, oldest_first=True)
/// と同じ窓が得られ、並びだけ古い順へ直す。
async fn window_after_pivot(
    ctx: &serenity::Context,
    channel_id: ChannelId,
    pivot: u64,
) -> Option<Vec<Message>> {
    let mut window = channel_id
        .messages(
            ctx,
            GetMessages::new()
                .after(MessageId::new(pivot))
                .limit(logic::DRAW_WINDOW as u8),
        )
        .await
        .ok()?;
    window.sort_by_key(|message| message.id.get());
    Some(window)
}

/// ランダム抽選（原本 draw_random_message）。
async fn draw_random_message(
    ctx: &serenity::Context,
    source_channel_id: ChannelId,
    exclude_id: u64,
) -> Option<Message> {
    // 最新 ID はチャンネル情報から取る（原本 last_message_id の
    // キャッシュ相当。取れなければ履歴の先頭で代用）。
    let latest_id = match source_channel_id.to_channel(ctx).await {
        Ok(channel) => channel
            .guild()
            .and_then(|guild_channel| guild_channel.last_message_id)
            .map(|id| id.get()),
        Err(_) => None,
    };
    let latest_id = match latest_id {
        Some(id) => id,
        None => {
            let page = source_channel_id
                .messages(ctx, GetMessages::new().limit(1))
                .await
                .ok()?;
            page.first()?.id.get()
        }
    };
    let floor = logic::draw_floor(source_channel_id.get(), latest_id);
    let mut rng = StdRng::from_entropy();
    for _ in 0..logic::DRAW_ATTEMPTS {
        let pivot = logic::pick_pivot(floor, latest_id, &mut rng);
        let Some(window) = window_after_pivot(ctx, source_channel_id, pivot).await else {
            continue;
        };
        let eligible: Vec<&Message> = window
            .iter()
            .filter(|candidate| is_eligible(candidate, exclude_id))
            .collect();
        if let Some(chosen) = logic::choose_from_window(&eligible, &mut rng) {
            return Some((*chosen).clone());
        }
    }
    // フォールバック: 窓が全部空だった場合のみ最古発言を引く。
    let first = oldest_message(ctx, source_channel_id).await?;
    if is_eligible(&first, exclude_id) {
        Some(first)
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// Webhook 再投稿（原本 _webhook_for / _repost）
// ---------------------------------------------------------------------

/// チャンネルの (Webhook 親チャンネル, スレッド ID) を解決する
/// （translation.rs と同型）。
async fn parent_and_thread(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Option<(ChannelId, Option<ChannelId>)> {
    let channel = channel_id.to_channel(ctx).await.ok()?;
    let guild = channel.guild()?;
    match guild.kind {
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread => {
            Some((guild.parent_id?, Some(channel_id)))
        }
        ChannelType::Text | ChannelType::News => Some((channel_id, None)),
        _ => None,
    }
}

async fn get_or_create_webhook(
    ctx: &serenity::Context,
    parent_id: ChannelId,
) -> Result<serenity::Webhook, Error> {
    let webhooks = parent_id.webhooks(ctx).await?;
    if let Some(found) = webhooks
        .into_iter()
        .find(|hook| hook.name.as_deref() == Some(logic::WEBHOOK_NAME))
    {
        return Ok(found);
    }
    Ok(parent_id
        .create_webhook(ctx, CreateWebhook::new(logic::WEBHOOK_NAME))
        .await?)
}

/// Bot のそのチャンネルでの権限（translation.rs と同型）。
async fn bot_permissions(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Option<serenity::Permissions> {
    let channel = ctx.http.get_channel(channel_id).await.ok()?;
    let serenity::Channel::Guild(guild_channel) = channel else {
        return None;
    };
    let guild = ctx.cache.guild(guild_channel.guild_id)?;
    let bot_id = ctx.cache.current_user().id;
    let bot_member = guild.members.get(&bot_id)?;
    Some(guild.user_permissions_in(&guild_channel, bot_member))
}

/// 掘り返し元発言を Webhook で再投稿する（原本 _repost）。
async fn repost(
    ctx: &serenity::Context,
    channel_id: ChannelId,
    source: &Message,
) -> Result<(), Error> {
    let Some((parent_id, thread_id)) = parent_and_thread(ctx, channel_id).await else {
        return Ok(());
    };
    let webhook = get_or_create_webhook(ctx, parent_id).await?;
    // 添付が取得できない場合は本文だけでも再投稿する（原本どおり）。
    let mut files: Vec<CreateAttachment> = Vec::new();
    for attachment in &source.attachments {
        match attachment.download().await {
            Ok(bytes) => files.push(CreateAttachment::bytes(bytes, attachment.filename.clone())),
            Err(error) => {
                tracing::debug!("コメントガチャの添付取得に失敗しました: {error}");
            }
        }
    }
    // メンション無力化用の名前表（ユーザー＝発言の mentions、
    // ロール＝ギルドのロール名）。
    let user_names: HashMap<u64, String> = source
        .mentions
        .iter()
        .map(|user| (user.id.get(), user.display_name().to_string()))
        .collect();
    let mut role_names: HashMap<u64, String> = HashMap::new();
    if let Some(guild_id) = source.guild_id {
        if let Some(guild) = ctx.cache.guild(guild_id) {
            for role_id in &source.mention_roles {
                if let Some(role) = guild.roles.get(role_id) {
                    role_names.insert(role_id.get(), role.name.clone());
                }
            }
        }
    }
    let neutralized = logic::neutralize_mentions(&source.content, &user_names, &role_names);
    let content: String = neutralized.chars().take(2000).collect();
    let username: String = source
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .unwrap_or_else(|| source.author.display_name().to_string())
        .chars()
        .take(80)
        .collect();
    // アバターは原本 display_avatar（ギルドアバター優先）。キャッシュの
    // メンバー情報から引けた場合はそちらを使い、無ければユーザー側に倒す。
    let avatar_url = source
        .guild_id
        .and_then(|gid| ctx.cache.guild(gid))
        .and_then(|guild| {
            guild
                .members
                .get(&source.author.id)
                .map(|member| member.face())
        })
        .unwrap_or_else(|| source.author.face());
    let mut builder = ExecuteWebhook::new()
        .username(username)
        .avatar_url(avatar_url)
        .allowed_mentions(CreateAllowedMentions::new());
    if !content.is_empty() {
        builder = builder.content(content);
    }
    if !files.is_empty() {
        builder = builder.add_files(files);
    }
    if let Some(thread) = thread_id {
        builder = builder.in_thread(thread);
    }
    webhook.execute(ctx, false, builder).await?;
    Ok(())
}

// ---------------------------------------------------------------------
// Message フック（原本 CommentGachaCog.on_message）
// main.rs の Message イベントから呼ぶ想定。
// ---------------------------------------------------------------------

pub async fn handle_message(
    ctx: &serenity::Context,
    message: &Message,
    data: &Data,
) -> Result<(), Error> {
    if message.author.bot {
        return Ok(());
    }
    if !message.content.contains(logic::TRIGGER_PHRASE) {
        return Ok(());
    }
    let Some(guild_id) = message.guild_id else {
        return Ok(());
    };
    if !guard_allows(ctx, data, message) {
        return Ok(());
    }
    let settings = load_settings(data, guild_id.get() as i64);
    if !settings.enabled {
        return Ok(());
    }
    let blocked_trigger: HashSet<i64> = settings
        .blocked_trigger_channel_ids
        .iter()
        .copied()
        .collect();
    if blocked_trigger.contains(&(message.channel_id.get() as i64)) {
        return Ok(());
    }
    // 掘り返し先の解決（メンション → #名前 → 発動チャンネル）。
    let mention_ids: Vec<u64> = message
        .mention_channels
        .iter()
        .map(|mention| mention.id.get())
        .collect();
    // キャッシュ参照（CacheRef は Send でない）を await の前に落とす。
    let cached_channels: Option<Vec<(u64, String)>> = ctx.cache.guild(guild_id).map(|guild| {
        guild
            .channels
            .values()
            .map(|channel| (channel.id.get(), channel.name.clone()))
            .chain(
                guild
                    .threads
                    .iter()
                    .map(|thread| (thread.id.get(), thread.name.clone())),
            )
            .collect()
    });
    let guild_channels: Vec<(u64, String)> = match cached_channels {
        Some(list) => list,
        None => {
            // キャッシュにギルドが無い場合は API でチャンネル表と
            // アクティブスレッドを引き、#名前 でも解決できるようにする
            // （原本は guild.channels が常に見える前提）。
            let mut list: Vec<(u64, String)> = Vec::new();
            if let Ok(channels) = guild_id.channels(ctx).await {
                for channel in channels.values() {
                    list.push((channel.id.get(), channel.name.clone()));
                }
            }
            if let Ok(threads) = guild_id.get_active_threads(ctx).await {
                for thread in threads.threads {
                    list.push((thread.id.get(), thread.name.clone()));
                }
            }
            list
        }
    };
    let source_channel_id =
        match logic::resolve_source_channel(&message.content, &mention_ids, &guild_channels) {
            logic::SourceResolution::TriggerChannel => message.channel_id,
            logic::SourceResolution::Channel(id) => ChannelId::new(id),
            logic::SourceResolution::Unresolved => return Ok(()),
        };
    let blocked_source: HashSet<i64> = settings
        .blocked_source_channel_ids
        .iter()
        .copied()
        .collect();
    if blocked_source.contains(&(source_channel_id.get() as i64)) {
        return Ok(());
    }

    let channel_id = message.channel_id.get();
    let lock = channel_lock(channel_id);
    let Ok(_guard) = lock.try_lock() else {
        return Ok(());
    };
    let now = data.monotonic_now();
    {
        let last = channel_state().last_drawn.lock().unwrap();
        if logic::cooldown_blocks(
            last.get(&channel_id).copied(),
            now,
            settings.cooldown_seconds,
        ) {
            return Ok(());
        }
    }
    channel_state()
        .last_drawn
        .lock()
        .unwrap()
        .insert(channel_id, now);

    // 権限: 投稿先の Webhook 管理 + 掘り返し元の履歴閲覧。
    let post_perms = bot_permissions(ctx, message.channel_id).await;
    let source_perms = if source_channel_id == message.channel_id {
        post_perms
    } else {
        bot_permissions(ctx, source_channel_id).await
    };
    if let (Some(post), Some(source)) = (post_perms, source_perms) {
        if !(post.manage_webhooks() && source.read_message_history()) {
            tracing::warn!(
                "コメントガチャにはWebhook管理とメッセージ履歴の閲覧権限が必要です (guild={} channel={} source={})",
                guild_id.get(),
                channel_id,
                source_channel_id.get()
            );
            return Ok(());
        }
    }

    let Some(source_message) = draw_random_message(ctx, source_channel_id, message.id.get()).await
    else {
        return Ok(());
    };
    if let Err(error) = repost(ctx, message.channel_id, &source_message).await {
        tracing::warn!("コメントガチャの再投稿に失敗しました: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_conversion_matches_logic() {
        let raw = SupportJson::Obj(vec![
            ("enabled".to_string(), SupportJson::Bool(false)),
            ("cooldown_seconds".to_string(), SupportJson::Int(30)),
            (
                "blocked_source_channel_ids".to_string(),
                SupportJson::Arr(vec![SupportJson::Int(5), SupportJson::Int(5)]),
            ),
        ]);
        let settings = logic::normalize_settings(Some(&to_logic_json(&raw)));
        assert!(!settings.enabled);
        assert_eq!(settings.cooldown_seconds, 30);
        assert_eq!(settings.blocked_source_channel_ids, vec![5]);
        // 未設定は既定（有効・1秒・ブラックリストなし）。
        let defaults = logic::normalize_settings(Some(&to_logic_json(&SupportJson::Obj(vec![]))));
        assert_eq!(defaults, logic::CommentGachaSettings::default());
    }

    #[test]
    fn candidate_mapping() {
        assert_eq!(logic::MESSAGE_TYPE_DEFAULT, 0);
        assert_eq!(logic::MESSAGE_TYPE_REPLY, 19);
        assert_eq!(logic::WEBHOOK_NAME, "AGOBOT-CommentGacha");
        assert_eq!(COMMENTGACHA_ACTION_ID, "general:commentgacha");
    }
}
