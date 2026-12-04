//! 抽選（giveaway）配線（原本: src/core/game/giveaway/cog.py）。
//!
//! 状態は giveaway.json に Python 版 KVStore と同形式で保存する
//! （キー=メッセージID文字列、値は Python dict 形式）。
//! Python 版は KVStore（DB）保存だが、AGOBOT ではローカル JSON で代替する。
//! コイン画像サムネイル（coin_embed の添付）は付けない。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, MessageId,
    RoleId, UserId,
};

use super::wallet::LocalWallet;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::game::giveaway::{
    Giveaway, GiveawayStatus, JOIN_PREFIX, KEEP_FINISHED_SECONDS, MANAGE_PREFIX, MAX_COST,
    MAX_MINUTES, MAX_WINNERS,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::logic::support::emojis::{RESTART, TICKET};
use crate::shared::json_store::{DirtyFlush, JsonStore};

const COIN_COLOR: u32 = 0xF1C40F;

/// 抽選の状態ストア（タイマータスクと共有するため Data 側は Arc）。
pub struct GiveawayFeature {
    file: JsonStore,
    pub entries: HashMap<String, Giveaway>,
    rng: StdRng,
}

fn as_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

fn as_u64(value: Option<&Json>) -> u64 {
    as_i64(value).max(0) as u64
}

fn as_opt_u64(value: Option<&Json>) -> Option<u64> {
    match value {
        Some(Json::Int(n)) if *n > 0 => Some(*n as u64),
        Some(Json::Num(n)) if *n > 0.0 => Some(*n as u64),
        _ => None,
    }
}

fn as_opt_string(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn as_id_list(value: Option<&Json>) -> Vec<u64> {
    match value {
        Some(Json::Arr(items)) => items.iter().map(|item| as_u64(Some(item))).collect(),
        _ => Vec::new(),
    }
}

fn giveaway_to_json(g: &Giveaway) -> Json {
    let ids = |list: &[u64]| {
        Json::Arr(
            list.iter()
                .map(|id| Json::Int(*id as i64))
                .collect::<Vec<_>>(),
        )
    };
    let opt_id = |value: Option<u64>| match value {
        Some(id) => Json::Int(id as i64),
        None => Json::Null,
    };
    let opt_text = |value: &Option<String>| match value {
        Some(text) => Json::Str(text.clone()),
        None => Json::Null,
    };
    Json::Obj(vec![
        ("guild_id".to_string(), Json::Int(g.guild_id as i64)),
        ("channel_id".to_string(), Json::Int(g.channel_id as i64)),
        ("host_id".to_string(), Json::Int(g.host_id as i64)),
        ("prize".to_string(), Json::Str(g.prize.clone())),
        ("winners".to_string(), Json::Int(g.winners_count)),
        ("ends_at".to_string(), Json::Int(g.ends_at)),
        ("role_id".to_string(), opt_id(g.role_id)),
        ("cost".to_string(), Json::Int(g.cost)),
        (
            "winner_dm_message".to_string(),
            opt_text(&g.winner_dm_message),
        ),
        ("winner_dm_link".to_string(), opt_text(&g.winner_dm_link)),
        ("entrants".to_string(), ids(&g.entrants)),
        ("paid".to_string(), ids(&g.paid)),
        ("winner_ids".to_string(), ids(&g.winner_ids)),
        (
            "status".to_string(),
            Json::Str(g.status.as_str().to_string()),
        ),
    ])
}

fn giveaway_from_json(value: &Json) -> Option<Giveaway> {
    let status = match value.get("status") {
        Some(Json::Str(text)) => match text.as_str() {
            "running" => GiveawayStatus::Running,
            "ended" => GiveawayStatus::Ended,
            "cancelled" => GiveawayStatus::Cancelled,
            _ => return None,
        },
        _ => return None,
    };
    Some(Giveaway {
        guild_id: as_u64(value.get("guild_id")),
        channel_id: as_u64(value.get("channel_id")),
        host_id: as_u64(value.get("host_id")),
        prize: match value.get("prize") {
            Some(Json::Str(text)) => text.clone(),
            _ => String::new(),
        },
        winners_count: as_i64(value.get("winners")),
        ends_at: as_i64(value.get("ends_at")),
        role_id: as_opt_u64(value.get("role_id")),
        cost: as_i64(value.get("cost")),
        winner_dm_message: as_opt_string(value.get("winner_dm_message")),
        winner_dm_link: as_opt_string(value.get("winner_dm_link")),
        entrants: as_id_list(value.get("entrants")),
        paid: as_id_list(value.get("paid")),
        winner_ids: as_id_list(value.get("winner_ids")),
        status,
    })
}

impl GiveawayFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("GIVEAWAY_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/giveaway.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut entries = HashMap::new();
        if let Json::Obj(pairs) = file.state() {
            for (key, value) in pairs {
                if let Some(g) = giveaway_from_json(value) {
                    entries.insert(key.clone(), g);
                }
            }
        }
        Self { file, entries, rng }
    }

    /// 終了処理（entries と rng の同時借用を impl 内に閉じる）。
    fn finish_with_rng(&mut self, key: &str, now: i64) -> Option<Giveaway> {
        let entry = self.entries.get_mut(key)?;
        if !entry.finish(now, &mut self.rng) {
            return None;
        }
        let snapshot = entry.clone();
        self.sync();
        Some(snapshot)
    }

    /// 再抽選（同上）。新しい当選者を返す。
    fn reroll_with_rng(&mut self, key: &str) -> Option<(Giveaway, Vec<u64>)> {
        let entry = self.entries.get_mut(key)?;
        let new = entry.reroll(&mut self.rng);
        if new.is_empty() {
            return None;
        }
        let snapshot = entry.clone();
        self.sync();
        Some((snapshot, new))
    }

    fn sync(&mut self) {
        let pairs: Vec<(String, Json)> = self
            .entries
            .iter()
            .map(|(key, g)| (key.clone(), giveaway_to_json(g)))
            .collect();
        self.file.update(|slot| *slot = Json::Obj(pairs));
        self.file.flush();
    }

    pub fn get(&self, message_id: u64) -> Option<Giveaway> {
        self.entries.get(&message_id.to_string()).cloned()
    }
}

/// 抽選メッセージの Embed（Python 版 build_embed。画像添付は無し）。
pub fn giveaway_embed(g: &Giveaway) -> CreateEmbed {
    let title = match g.status {
        GiveawayStatus::Running => format!("{TICKET} 抽選: {}", g.prize),
        GiveawayStatus::Ended => format!("🎉 抽選結果: {}", g.prize),
        GiveawayStatus::Cancelled => format!("🚫 抽選（中止）: {}", g.prize),
    };
    let mut embed = CreateEmbed::new()
        .title(title)
        .colour(COIN_COLOR)
        .field("当選人数", format!("{} 人", g.winners_count), true)
        .field("参加者", format!("{} 人", g.entrants.len()), true)
        .field("主催", format!("<@{}>", g.host_id), true);
    if let Some(role_id) = g.role_id {
        embed = embed.field("参加条件", format!("<@&{role_id}> のロール"), true);
    }
    if g.cost > 0 {
        embed = embed.field(
            "参加費",
            format!("{} AGO（取り消し・中止なら返金）", fmt_thousands(g.cost)),
            true,
        );
    }
    match g.status {
        GiveawayStatus::Running => {
            embed = embed.description(format!(
                "下の「参加する」を押して参加。もう一度押すと取り消せます。\n締め切り: <t:{}:R>",
                g.ends_at
            ));
        }
        GiveawayStatus::Ended => {
            let mut description = if g.winner_ids.is_empty() {
                "参加者がいなかったため、当選者はいません。".to_string()
            } else {
                let mentions: Vec<String> =
                    g.winner_ids.iter().map(|id| format!("<@{id}>")).collect();
                format!("当選: {}", mentions.join(" "))
            };
            if g.winner_dm_message.is_some() || g.winner_dm_link.is_some() {
                description += "\n当選者へDMで案内を送信します。";
            }
            embed = embed.description(description);
        }
        GiveawayStatus::Cancelled => {
            embed = embed.description("この抽選は中止されました。");
        }
    }
    embed
}

pub fn giveaway_components(message_id: u64, g: &Giveaway) -> Vec<CreateActionRow> {
    let mut buttons = Vec::new();
    if g.status == GiveawayStatus::Running {
        buttons.push(
            CreateButton::new(format!("{JOIN_PREFIX}{message_id}"))
                .label("参加する / 取り消す")
                .style(ButtonStyle::Success)
                .emoji(serenity::ReactionType::Custom {
                    animated: false,
                    id: serenity::EmojiId::new(1559334882809872474),
                    name: Some("PREMIUM_AGO_TICKET".to_string()),
                }),
        );
    }
    if g.status != GiveawayStatus::Cancelled {
        buttons.push(
            CreateButton::new(format!("{MANAGE_PREFIX}{message_id}"))
                .label("管理")
                .style(ButtonStyle::Secondary),
        );
    }
    if buttons.is_empty() {
        Vec::new()
    } else {
        vec![CreateActionRow::Buttons(buttons)]
    }
}

fn refund(
    feature: &Arc<Mutex<GiveawayFeature>>,
    wallet: &LocalWallet,
    message_id: u64,
    user_id: u64,
) -> bool {
    let cost = {
        let guard = feature.lock().unwrap();
        match guard.entries.get(&message_id.to_string()) {
            Some(g) if g.cost > 0 && g.paid.contains(&user_id) => g.cost,
            _ => return true,
        }
    };
    match wallet.change_balance(user_id, cost, false) {
        ChangeOutcome::Updated(_) => {
            let mut guard = feature.lock().unwrap();
            if let Some(g) = guard.entries.get_mut(&message_id.to_string()) {
                g.clear_paid(user_id);
            }
            guard.sync();
            true
        }
        _ => {
            tracing::error!(
                "giveaway: 返金に失敗しました。手動で戻してください: user={user_id} amount={cost}"
            );
            false
        }
    }
}

/// 参加/取り消し（Python 版 toggle_entry）。結果の文章を返す。
/// 呼び出し側がメッセージの再描画（refresh_message）を行う。
pub fn toggle_entry(
    data: &Data,
    message_id: u64,
    user_id: u64,
    is_bot: bool,
    role_ids: &[u64],
) -> String {
    let key = message_id.to_string();
    let current = {
        let guard = data.giveaway.lock().unwrap();
        guard.entries.get(&key).cloned()
    };
    let Some(g) = current else {
        return "この抽選はもう締め切られています。".to_string();
    };
    if g.status != GiveawayStatus::Running {
        return "この抽選はもう締め切られています。".to_string();
    }
    if g.has_entrant(user_id) {
        if !refund(&data.giveaway, &data.wallet, message_id, user_id) {
            return "返金に失敗したため、参加は取り消していません。時間を置いてもう一度押してください。"
                .to_string();
        }
        let mut guard = data.giveaway.lock().unwrap();
        if let Some(entry) = guard.entries.get_mut(&key) {
            entry.remove_entrant(user_id);
        }
        guard.sync();
        let note = if g.cost > 0 {
            format!("（参加費 {} AGO を返金しました）", fmt_thousands(g.cost))
        } else {
            String::new()
        };
        return format!("参加を取り消しました。{note}");
    }
    if is_bot {
        return "Bot は参加できません。".to_string();
    }
    if let Some(role_id) = g.role_id {
        if !role_ids.contains(&role_id) {
            return format!("この抽選に参加するには <@&{role_id}> のロールが必要です。");
        }
    }
    if g.cost > 0 {
        match data.wallet.change_balance(user_id, -g.cost, true) {
            ChangeOutcome::Updated(_) => {}
            ChangeOutcome::Insufficient => {
                return format!(
                    "残高が足りません（参加費 {} AGO）。`/user_status` で確認してください。",
                    fmt_thousands(g.cost)
                );
            }
            ChangeOutcome::Failed => {
                return "参加費の支払いでエラーが起きました。残高は変わっていません。".to_string();
            }
        }
    }
    let mut guard = data.giveaway.lock().unwrap();
    if let Some(entry) = guard.entries.get_mut(&key) {
        entry.add_entrant(user_id);
    }
    guard.sync();
    let note = if g.cost > 0 {
        format!("（参加費 {} AGO を支払いました）", fmt_thousands(g.cost))
    } else {
        String::new()
    };
    format!("参加しました！ もう一度押すと取り消せます。{note}")
}

/// 抽選メッセージを現在の状態で更新する。
pub async fn refresh_message(
    http: &serenity::Context,
    feature: &Arc<Mutex<GiveawayFeature>>,
    message_id: u64,
) {
    let g = {
        let guard = feature.lock().unwrap();
        guard.entries.get(&message_id.to_string()).cloned()
    };
    let Some(g) = g else { return };
    let _ = ChannelId::new(g.channel_id)
        .edit_message(
            http,
            MessageId::new(message_id),
            serenity::EditMessage::new()
                .embed(giveaway_embed(&g))
                .components(giveaway_components(message_id, &g)),
        )
        .await;
}

async fn announce(http: &serenity::Context, g: &Giveaway, text: String) {
    let _ = ChannelId::new(g.channel_id)
        .send_message(http, CreateMessage::new().content(text))
        .await;
}

async fn dm_winners(http: &serenity::Context, g: &Giveaway, winners: &[u64]) {
    let mut text = format!("🎉 抽選「{}」に当選しました！", g.prize);
    if let Some(message) = &g.winner_dm_message {
        text += &format!("\n{message}");
    }
    if let Some(link) = &g.winner_dm_link {
        text += &format!("\n{link}");
    }
    for winner in winners {
        let Ok(channel) = UserId::new(*winner).create_dm_channel(http).await else {
            continue;
        };
        let _ = channel
            .send_message(http, CreateMessage::new().content(text.clone()))
            .await;
    }
}

/// 抽選して終了する（Python 版 finish）。終了したら true。
pub async fn finish_giveaway(
    http: &serenity::Context,
    feature: &Arc<Mutex<GiveawayFeature>>,
    message_id: u64,
) -> bool {
    let key = message_id.to_string();
    let g = {
        let mut guard = feature.lock().unwrap();
        let Some(snapshot) =
            guard.finish_with_rng(&key, crate::features::general::econ::now_secs())
        else {
            return false;
        };
        snapshot
    };
    refresh_message(http, feature, message_id).await;
    if g.winner_ids.is_empty() {
        announce(
            http,
            &g,
            format!(
                "**{}** の抽選は参加者がいなかったため、当選者はいません。",
                g.prize
            ),
        )
        .await;
    } else {
        let mentions: Vec<String> = g.winner_ids.iter().map(|id| format!("<@{id}>")).collect();
        announce(
            http,
            &g,
            format!(
                "🎉 **{}** の当選者: {} おめでとうございます！",
                g.prize,
                mentions.join(" ")
            ),
        )
        .await;
        dm_winners(http, &g, &g.winner_ids).await;
    }
    true
}

/// 中止する（参加費は全員に返金。Python 版 cancel）。中止したら true。
pub async fn cancel_giveaway(
    http: &serenity::Context,
    feature: &Arc<Mutex<GiveawayFeature>>,
    wallet: &LocalWallet,
    message_id: u64,
) -> bool {
    let key = message_id.to_string();
    let paid: Vec<u64> = {
        let guard = feature.lock().unwrap();
        match guard.entries.get(&key) {
            Some(g) if g.status == GiveawayStatus::Running => g.paid.clone(),
            _ => return false,
        }
    };
    for user_id in paid {
        refund(feature, wallet, message_id, user_id);
    }
    {
        let mut guard = feature.lock().unwrap();
        let Some(entry) = guard.entries.get_mut(&key) else {
            return false;
        };
        if !entry.cancel(crate::features::general::econ::now_secs()) {
            return false;
        }
        guard.sync();
    }
    refresh_message(http, feature, message_id).await;
    true
}

/// 再抽選する（Python 版 reroll）。新しい当選者を返す。
pub async fn reroll_giveaway(
    http: &serenity::Context,
    feature: &Arc<Mutex<GiveawayFeature>>,
    message_id: u64,
) -> Vec<u64> {
    let key = message_id.to_string();
    let (g, new) = {
        let mut guard = feature.lock().unwrap();
        let Some(pair) = guard.reroll_with_rng(&key) else {
            return Vec::new();
        };
        pair
    };
    refresh_message(http, feature, message_id).await;
    let mentions: Vec<String> = new.iter().map(|id| format!("<@{id}>")).collect();
    announce(
        http,
        &g,
        format!(
            "{RESTART} **{}** を再抽選しました。当選: {}",
            g.prize,
            mentions.join(" ")
        ),
    )
    .await;
    dm_winners(http, &g, &new).await;
    new
}

/// 終了タイマーを張る（Python 版 schedule / _timer）。
pub fn schedule(ctx: serenity::Context, feature: Arc<Mutex<GiveawayFeature>>, message_id: u64) {
    let ends_at = {
        let guard = feature.lock().unwrap();
        guard
            .entries
            .get(&message_id.to_string())
            .map(|g| g.ends_at)
    };
    let Some(ends_at) = ends_at else { return };
    tokio::spawn(async move {
        let delay = ends_at - crate::features::general::econ::now_secs();
        if delay > 0 {
            tokio::time::sleep(Duration::from_secs(delay as u64)).await;
        }
        finish_giveaway(&ctx, &feature, message_id).await;
    });
}

/// 起動時の再開（Python 版 resume）。保持期間を過ぎた終了分は破棄し、
/// 進行中のもののタイマーを張り直す。main.rs の setup から呼ぶ。
pub fn resume(ctx: serenity::Context, data: &Data) {
    let now = crate::features::general::econ::now_secs();
    let running: Vec<u64> = {
        let mut guard = data.giveaway.lock().unwrap();
        guard.entries.retain(|_, g| {
            !(g.status != GiveawayStatus::Running && now - g.ends_at > KEEP_FINISHED_SECONDS)
        });
        guard.sync();
        guard
            .entries
            .iter()
            .filter(|(_, g)| g.status == GiveawayStatus::Running)
            .filter_map(|(key, _)| key.parse::<u64>().ok())
            .collect()
    };
    for message_id in running {
        schedule(ctx.clone(), data.giveaway.clone(), message_id);
    }
}

fn member_can_manage(interaction: &serenity::ComponentInteraction, g: &Giveaway) -> bool {
    let has_manage_guild = interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|perms| perms.contains(serenity::Permissions::MANAGE_GUILD))
        .unwrap_or(false);
    g.can_manage(interaction.user.id.get(), has_manage_guild)
}

/// 永続ボタン（参加・管理・管理サブ操作）を main.rs から受ける。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    let custom_id = interaction.data.custom_id.clone();
    if let Some(rest) = custom_id.strip_prefix(JOIN_PREFIX) {
        let Ok(message_id) = rest.parse::<u64>() else {
            return Ok(());
        };
        interaction
            .create_response(
                ctx,
                serenity::CreateInteractionResponse::Defer(
                    serenity::CreateInteractionResponseMessage::new().ephemeral(true),
                ),
            )
            .await?;
        let role_ids: Vec<u64> = interaction
            .member
            .as_ref()
            .map(|member| member.roles.iter().map(|role| role.get()).collect())
            .unwrap_or_default();
        let text = toggle_entry(
            data,
            message_id,
            interaction.user.id.get(),
            interaction.user.bot,
            &role_ids,
        );
        interaction
            .create_followup(
                ctx,
                serenity::CreateInteractionResponseFollowup::new()
                    .content(text)
                    .ephemeral(true),
            )
            .await?;
        refresh_message(ctx, &data.giveaway, message_id).await;
        return Ok(());
    }
    if let Some(rest) = custom_id.strip_prefix(MANAGE_PREFIX) {
        let Ok(message_id) = rest.parse::<u64>() else {
            return Ok(());
        };
        let g = data.giveaway.lock().unwrap().get(message_id);
        let Some(g) = g else {
            respond_ephemeral(ctx, interaction, "この抽選のデータが見つかりません。").await?;
            return Ok(());
        };
        if !member_can_manage(interaction, &g) {
            respond_ephemeral(
                ctx,
                interaction,
                "管理できるのは主催者とサーバー管理者だけです。",
            )
            .await?;
            return Ok(());
        }
        let buttons = if g.status == GiveawayStatus::Running {
            vec![
                CreateButton::new(format!("giveaway:do:end:{message_id}"))
                    .label("今すぐ抽選して終了")
                    .style(ButtonStyle::Primary),
                CreateButton::new(format!("giveaway:do:cancel:{message_id}"))
                    .label("中止（参加費は返金）")
                    .style(ButtonStyle::Danger),
            ]
        } else {
            vec![
                CreateButton::new(format!("giveaway:do:reroll:{message_id}"))
                    .label("再抽選")
                    .style(ButtonStyle::Primary),
            ]
        };
        interaction
            .create_response(
                ctx,
                serenity::CreateInteractionResponse::Message(
                    serenity::CreateInteractionResponseMessage::new()
                        .content("この抽選の操作を選んでください。")
                        .components(vec![CreateActionRow::Buttons(buttons)])
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if let Some(rest) = custom_id.strip_prefix("giveaway:do:") {
        let mut parts = rest.splitn(2, ':');
        let (Some(action), Some(id_text)) = (parts.next(), parts.next()) else {
            return Ok(());
        };
        let Ok(message_id) = id_text.parse::<u64>() else {
            return Ok(());
        };
        let g = data.giveaway.lock().unwrap().get(message_id);
        let Some(g) = g else {
            respond_ephemeral(ctx, interaction, "この抽選のデータが見つかりません。").await?;
            return Ok(());
        };
        if !member_can_manage(interaction, &g) {
            respond_ephemeral(
                ctx,
                interaction,
                "管理できるのは主催者とサーバー管理者だけです。",
            )
            .await?;
            return Ok(());
        }
        let text: String = match action {
            "end" => {
                if finish_giveaway(ctx, &data.giveaway, message_id).await {
                    "抽選して終了しました。".to_string()
                } else {
                    "この抽選はもう終わっています。".to_string()
                }
            }
            "cancel" => {
                if cancel_giveaway(ctx, &data.giveaway, &data.wallet, message_id).await {
                    "中止しました。".to_string()
                } else {
                    "この抽選はもう終わっています。".to_string()
                }
            }
            "reroll" => {
                let new = reroll_giveaway(ctx, &data.giveaway, message_id).await;
                if new.is_empty() {
                    "再抽選できる参加者が残っていません。".to_string()
                } else {
                    let mentions: Vec<String> = new.iter().map(|id| format!("<@{id}>")).collect();
                    format!("再抽選しました: {}", mentions.join(" "))
                }
            }
            _ => return Ok(()),
        };
        interaction
            .create_response(
                ctx,
                serenity::CreateInteractionResponse::UpdateMessage(
                    serenity::CreateInteractionResponseMessage::new()
                        .content(text)
                        .components(Vec::new()),
                ),
            )
            .await?;
        return Ok(());
    }
    Ok(())
}

/// /giveaway: 抽選を作成する（Python 版 giveaway コマンド）。
#[poise::command(slash_command, rename = "giveaway")]
#[allow(clippy::too_many_arguments)]
pub async fn giveaway_command(
    ctx: Context<'_>,
    #[description = "賞品"] prize: String,
    #[description = "当選人数"]
    #[min = 1]
    #[max = 20]
    winners: i64,
    #[description = "期間（分）"]
    #[min = 1]
    #[max = 20160]
    minutes: i64,
    #[description = "投稿先チャンネル"] channel: Option<ChannelId>,
    #[description = "参加に必要なロール"] required_role: Option<RoleId>,
    #[description = "参加費（AGO）"]
    #[min = 0]
    #[max = 100000]
    cost: Option<i64>,
    #[description = "当選者へのDM文"] winner_dm_message: Option<String>,
    #[description = "当選者へのDMリンク"] winner_dm_link: Option<String>,
) -> Result<(), Error> {
    let prize_len = prize.chars().count();
    if !(1..=200).contains(&prize_len)
        || !(1..=MAX_WINNERS).contains(&winners)
        || !(1..=MAX_MINUTES).contains(&minutes)
    {
        ctx.send(
            CreateReply::default()
                .content("入力が範囲外です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let cost = cost.unwrap_or(0).clamp(0, MAX_COST);
    let target = channel.unwrap_or_else(|| ctx.channel_id());
    let host_id = ctx.author().id.get();
    let guild_id = ctx.guild_id().map(|id| id.get()).unwrap_or(0);
    let now = crate::features::general::econ::now_secs();
    let draft = Giveaway::new(
        guild_id,
        target.get(),
        host_id,
        prize.clone(),
        winners,
        minutes,
        required_role.map(|role| role.get()),
        cost,
        winner_dm_message.clone(),
        winner_dm_link.clone(),
        now,
    );
    let http = ctx.serenity_context();
    let message = target
        .send_message(http, CreateMessage::new().embed(giveaway_embed(&draft)))
        .await;
    let Ok(message) = message else {
        ctx.send(
            CreateReply::default()
                .content(format!(
                    "<#{target}> に投稿できませんでした。Bot の権限を確認してください。"
                ))
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let message_id = message.id.get();
    {
        let mut guard = ctx.data().giveaway.lock().unwrap();
        guard.entries.insert(message_id.to_string(), draft);
        guard.sync();
    }
    let g = ctx.data().giveaway.lock().unwrap().get(message_id).unwrap();
    let _ = target
        .edit_message(
            http,
            message.id,
            serenity::EditMessage::new().components(giveaway_components(message_id, &g)),
        )
        .await;
    schedule(http.clone(), ctx.data().giveaway.clone(), message_id);
    ctx.send(
        CreateReply::default()
            .content(format!(
                "<#{target}> に抽選を出しました。メッセージの「管理」から終了・再抽選・中止ができます。"
            ))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn giveaway_state_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-giveaway-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = GiveawayFeature::load_from(path.clone(), StdRng::seed_from_u64(5));
        let mut g = Giveaway::new(
            1,
            2,
            3,
            "賞品".to_string(),
            2,
            60,
            Some(9),
            100,
            None,
            None,
            1_700_000_000,
        );
        g.add_entrant(42);
        feature.entries.insert("123".to_string(), g);
        feature.sync();
        let reloaded = GiveawayFeature::load_from(path.clone(), StdRng::seed_from_u64(5));
        let loaded = &reloaded.entries["123"];
        assert_eq!(loaded.prize, "賞品");
        assert_eq!(loaded.entrants, vec![42]);
        assert_eq!(loaded.paid, vec![42]);
        assert_eq!(loaded.role_id, Some(9));
        let _ = std::fs::remove_file(&path);
    }
}
