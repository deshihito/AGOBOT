//! 盗み配線（原本: src/core/general/circulation/cog.py の execute_steal / StealView）。
//!
//! StealStore（logic 側）の状態を steal.json に Python 版と同形式で保存する
//! （last は ISO 8601 文字列）。警棒・泥帽による逮捕は hub の prison へ記録し、
//! hub::save_prison で保存する。
//! パネルは /general の general:steal の代替として /steal で開く。
//!
//! TODO: 取引履歴（steal_success / steal_fine）は DB 依存のため未記録。

use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateSelectMenu, CreateSelectMenuKind, GuildId, Message,
    UserId,
};

use super::econ::{
    circ_from_support, followup_text_ephemeral, iso_from_epoch, now_secs, wait_owner_action,
};
use crate::features::game::prison_block;
use crate::features::game::wallet::LocalWallet;
use crate::features::{Context, Data, Error};
use crate::logic::game::hub::prison::{
    format_remaining, PrisonStore, BATON_PRISON_MINUTES, DAI_BATON_PRISON_MINUTES,
    DAI_MUD_HAT_PRISON_MINUTES, MUD_HAT_PRISON_MINUTES,
};
use crate::logic::general::circulation::steal::{
    fine_amount, steal_amount, StealStore, TARGET_MIN_BALANCE,
};
use crate::logic::general::items::{
    item_def, BATON_ITEM, BATON_REPEL_RATE, DAI_BATON_ITEM, DAI_MUD_HAT_BONUS_MAX_RATE,
    DAI_MUD_HAT_BONUS_MIN_RATE, DAI_MUD_HAT_ITEM, DAI_MUD_HAT_RATE_BONUS, MUD_HAT_BONUS_MAX_RATE,
    MUD_HAT_BONUS_MIN_RATE, MUD_HAT_ITEM, STEAL_GUARD_EFFECT, THIEF_AMOUNT_MULTIPLIER,
    THIEF_EFFECT, THIEF_RATE_BONUS,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::logic::support::messages::{circulation_action_failed, COIN_UPDATE_FAILED_UNCHANGED};
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);

pub const STEAL_RULES: &str = "\
・盗めるのは相手の残高の5%まで（最大500 AGO）
・失敗すると罰金100 AGO（残高が上限）
・残高1,000 AGO未満の相手からは盗めません
・同じサーバーのメンバー同士でのみ使えます
・盗んだ相手はしばらく保護されます";

/// 盗みの状態ストア。
pub struct StealFeature {
    file: JsonStore,
    pub store: StealStore,
    rng: StdRng,
}

impl StealFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("STEAL_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/steal.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let store = StealStore::from_json(&circ_from_support(file.state()));
        Self { file, store, rng }
    }

    fn sync(&mut self) {
        let state = self.store.state();
        let actors: Vec<(String, Json)> = state
            .actors
            .iter()
            .map(|(uid, entry)| {
                (
                    uid.clone(),
                    Json::Obj(vec![
                        (
                            "last".to_string(),
                            match entry.last {
                                Some(epoch) => Json::Str(iso_from_epoch(epoch)),
                                None => Json::Null,
                            },
                        ),
                        (
                            "day".to_string(),
                            match &entry.day {
                                Some(day) => Json::Str(day.clone()),
                                None => Json::Null,
                            },
                        ),
                        ("count".to_string(), Json::Int(entry.count)),
                    ]),
                )
            })
            .collect();
        let targets: Vec<(String, Json)> = state
            .targets
            .iter()
            .map(|(uid, entry)| {
                (
                    uid.clone(),
                    Json::Obj(vec![(
                        "last".to_string(),
                        match entry.last {
                            Some(epoch) => Json::Str(iso_from_epoch(epoch)),
                            None => Json::Null,
                        },
                    )]),
                )
            })
            .collect();
        let root = Json::Obj(vec![
            ("actors".to_string(), Json::Obj(actors)),
            ("targets".to_string(), Json::Obj(targets)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    fn transfer_fine(wallet: &LocalWallet, actor_id: u64, target_id: u64) -> Result<i64, String> {
        let actor_balance = wallet.balance(actor_id).unwrap_or(0);
        let fine = fine_amount(actor_balance);
        if fine <= 0 {
            return Ok(0);
        }
        match wallet.change_balance(actor_id, -fine, true) {
            ChangeOutcome::Insufficient => return Ok(0),
            ChangeOutcome::Failed => return Err(COIN_UPDATE_FAILED_UNCHANGED.to_string()),
            ChangeOutcome::Updated(_) => {}
        }
        match wallet.change_balance_with(target_id, fine, false, Some(NEW_USER_BALANCE)) {
            ChangeOutcome::Updated(_) => Ok(fine),
            _ => {
                let _ = wallet.change_balance(actor_id, fine, false);
                Err(COIN_UPDATE_FAILED_UNCHANGED.to_string())
            }
        }
    }

    fn steal_bonus(
        &mut self,
        wallet: &LocalWallet,
        actor_id: u64,
        target_id: u64,
        target_balance: i64,
        mud_item: &str,
    ) -> i64 {
        let (low, high) = if mud_item == DAI_MUD_HAT_ITEM {
            (DAI_MUD_HAT_BONUS_MIN_RATE, DAI_MUD_HAT_BONUS_MAX_RATE)
        } else {
            (MUD_HAT_BONUS_MIN_RATE, MUD_HAT_BONUS_MAX_RATE)
        };
        let mut wanted = (target_balance as f64 * self.rng.gen_range(low..=high)) as i64;
        if wanted <= 0 {
            return 0;
        }
        match wallet.change_balance(target_id, -wanted, true) {
            ChangeOutcome::Insufficient => {
                wanted = wallet.balance(target_id).unwrap_or(0).max(0);
                if wanted <= 0 {
                    return 0;
                }
                match wallet.change_balance(target_id, -wanted, true) {
                    ChangeOutcome::Updated(_) => {}
                    _ => return 0,
                }
            }
            ChangeOutcome::Updated(_) => {}
            ChangeOutcome::Failed => return 0,
        }
        match wallet.change_balance_with(actor_id, wanted, false, Some(NEW_USER_BALANCE)) {
            ChangeOutcome::Updated(_) => wanted,
            _ => {
                let _ = wallet.change_balance(target_id, wanted, false);
                0
            }
        }
    }
}

fn imprison(data: &Data, user_id: u64, minutes: f64, reason: &str, now: i64) {
    let mut store: std::sync::MutexGuard<'_, PrisonStore> = data.prison.lock().unwrap();
    store.imprison(user_id as i64, minutes, 0.0, reason, now as f64);
    crate::features::game::hub::save_prison(&store);
}

/// 盗みの実行本体（Python 版 execute_steal）。
pub fn execute_steal(
    data: &Data,
    actor_id: u64,
    target_id: u64,
    target_is_bot: bool,
    in_guild: bool,
) -> String {
    let now = now_secs();
    if !in_guild {
        return circulation_action_failed("盗むは同じサーバーのメンバー同士でのみ使えます。");
    }
    if actor_id == target_id {
        return circulation_action_failed("自分からは盗めません。");
    }
    if target_is_bot {
        return circulation_action_failed("Botからは盗めません。");
    }
    if let Some(blocked) = prison_block(data, actor_id) {
        return circulation_action_failed(&blocked);
    }
    let wallet = &data.wallet;
    let target_balance = wallet.balance(target_id).unwrap_or(0);
    if steal_amount(target_balance, 1.0, 1.0) <= 0 {
        return circulation_action_failed(&format!(
            "相手のコインが少ないため盗めません（残高 {} AGO 未満の相手は保護されます）。",
            fmt_thousands(TARGET_MIN_BALANCE)
        ));
    }
    let actor_key = actor_id.to_string();
    let target_key = target_id.to_string();
    let mut steal = data.steal.lock().unwrap();
    let mut reservation = match steal.store.reserve(&actor_key, &target_key, now as f64) {
        Ok(reservation) => reservation,
        Err(err) => return circulation_action_failed(&err),
    };
    let (guarded, dai_baton, baton, mud_item, thief) = {
        let mut items = data.items.lock().unwrap();
        let now = now_secs();
        (
            items.has_effect(&target_key, STEAL_GUARD_EFFECT, now),
            items.count(&target_key, DAI_BATON_ITEM, now),
            items.count(&target_key, BATON_ITEM, now),
            if items.count(&actor_key, DAI_MUD_HAT_ITEM, now) > 0 {
                Some(DAI_MUD_HAT_ITEM)
            } else if items.count(&actor_key, MUD_HAT_ITEM, now) > 0 {
                Some(MUD_HAT_ITEM)
            } else {
                None
            },
            items.has_effect(&actor_key, THIEF_EFFECT, now),
        )
    };
    // 警棒系（対象の所持で受動発動）。
    let mut repelled_by: Option<&'static str> = None;
    if !guarded {
        if dai_baton > 0 {
            repelled_by = Some(DAI_BATON_ITEM);
        } else if baton > 0 && steal.rng.gen::<f64>() < BATON_REPEL_RATE {
            repelled_by = Some(BATON_ITEM);
        }
    }
    if let Some(item_id) = repelled_by {
        let fine = match StealFeature::transfer_fine(wallet, actor_id, target_id) {
            Ok(fine) => fine,
            Err(err) => {
                steal.store.rollback_reservation(&mut reservation);
                steal.sync();
                return circulation_action_failed(&err);
            }
        };
        {
            let mut items = data.items.lock().unwrap();
            let _ = items.remove(&target_key, item_id, 1, now_secs());
        }
        let minutes = if item_id == DAI_BATON_ITEM {
            DAI_BATON_PRISON_MINUTES
        } else {
            BATON_PRISON_MINUTES
        };
        imprison(data, actor_id, minutes, "baton_counter", now);
        steal.store.commit_reservation(&mut reservation);
        steal.sync();
        let baton_name = item_def(item_id).map(|def| def.name).unwrap_or(item_id);
        let mut lines = vec![
            format!("🚔 **{baton_name}で撃退されました！**"),
            format!(
                "逮捕されました（あと{}はマネー系の操作ができません）。",
                format_remaining(minutes * 60.0)
            ),
        ];
        if fine > 0 {
            lines.push(format!(
                "罰金として <@{target_id}> に **{} AGO** を払いました。",
                fmt_thousands(fine)
            ));
        }
        return lines.join("\n");
    }
    // 泥帽系＋大怪盗効果。
    let mut rate_bonus = if mud_item == Some(DAI_MUD_HAT_ITEM) {
        DAI_MUD_HAT_RATE_BONUS
    } else {
        0.0
    };
    let mut amount_multiplier = 1.0;
    if thief {
        rate_bonus += THIEF_RATE_BONUS;
        amount_multiplier = THIEF_AMOUNT_MULTIPLIER;
    }
    let amount = steal_amount(target_balance, amount_multiplier, amount_multiplier);
    let success = {
        let StealFeature { store, rng, .. } = &mut *steal;
        !guarded && store.roll_success(rng, rate_bonus)
    };
    if success {
        match wallet.change_balance(target_id, -amount, true) {
            ChangeOutcome::Insufficient => {
                steal.store.rollback_reservation(&mut reservation);
                steal.sync();
                return circulation_action_failed(
                    "相手の残高が変わったため、今回は盗めませんでした。",
                );
            }
            ChangeOutcome::Failed => {
                steal.store.rollback_reservation(&mut reservation);
                steal.sync();
                return circulation_action_failed(COIN_UPDATE_FAILED_UNCHANGED);
            }
            ChangeOutcome::Updated(_) => {}
        }
        let credit =
            match wallet.change_balance_with(actor_id, amount, false, Some(NEW_USER_BALANCE)) {
                ChangeOutcome::Updated(balance) => balance,
                _ => {
                    let _ = wallet.change_balance(target_id, amount, false);
                    steal.store.rollback_reservation(&mut reservation);
                    steal.sync();
                    return circulation_action_failed(COIN_UPDATE_FAILED_UNCHANGED);
                }
            };
        let mut bonus = 0;
        if let Some(item_id) = mud_item {
            bonus = steal.steal_bonus(wallet, actor_id, target_id, target_balance, item_id);
            let mut items = data.items.lock().unwrap();
            let _ = items.remove(&actor_key, item_id, 1, now_secs());
        }
        steal.store.commit_reservation(&mut reservation);
        steal.sync();
        let mut lines = vec![format!(
            "🎉 **盗みに成功！** <@{target_id}> から **{} AGO** を盗みました。",
            fmt_thousands(amount)
        )];
        if bonus > 0 {
            let name = item_def(mud_item.unwrap_or_default())
                .map(|def| def.name)
                .unwrap_or_default();
            lines.push(format!(
                "🎩 **{name}の上乗せ！** 追加で **{} AGO** を奪いました。",
                fmt_thousands(bonus)
            ));
        }
        lines.push(format!(
            "あなたの残高: {} AGO",
            fmt_thousands(credit + bonus)
        ));
        return lines.join("\n");
    }
    // 失敗（防犯チャーム含む）。
    let fine = match StealFeature::transfer_fine(wallet, actor_id, target_id) {
        Ok(fine) => fine,
        Err(err) => {
            steal.store.rollback_reservation(&mut reservation);
            steal.sync();
            return circulation_action_failed(&err);
        }
    };
    let mut prison_note = String::new();
    if let Some(item_id) = mud_item {
        {
            let mut items = data.items.lock().unwrap();
            let _ = items.remove(&actor_key, item_id, 1, now_secs());
        }
        let minutes = if item_id == DAI_MUD_HAT_ITEM {
            DAI_MUD_HAT_PRISON_MINUTES
        } else {
            MUD_HAT_PRISON_MINUTES
        };
        imprison(data, actor_id, minutes, "mud_hat_failure", now);
        let name = item_def(item_id).map(|def| def.name).unwrap_or(item_id);
        prison_note = format!(
            "\n🚔 **{name}を使って失敗し、逮捕されました**（あと{}はマネー系の操作ができません）。",
            format_remaining(minutes * 60.0)
        );
    }
    steal.store.commit_reservation(&mut reservation);
    steal.sync();
    let head = if guarded {
        "🛡️ **盗みに失敗…** 相手の防犯チャームに弾かれて逃げられました。"
    } else {
        "🚨 **盗みに失敗…** 警戒されて逃げられました。"
    };
    if fine > 0 {
        format!(
            "{head}罰金として <@{target_id}> に **{} AGO** を払いました。{prison_note}",
            fmt_thousands(fine)
        )
    } else {
        format!("{head}（罰金はありませんでした）。{prison_note}")
    }
}

/// 盗みパネルの Embed（Python 版 StealView のテキスト版）。
pub fn steal_embed(data: &Data, user_id: u64) -> CreateEmbed {
    let now = now_secs();
    let status = {
        let mut steal = data.steal.lock().unwrap();
        steal.store.actor_status(&user_id.to_string(), now as f64)
    };
    let balance = data.wallet.balance(user_id).unwrap_or(0);
    let cooldown = if status.cooldown_remaining > 0.0 {
        format!(
            "あと約{}分",
            (status.cooldown_remaining / 60.0).ceil() as i64
        )
    } else {
        "実行可能".to_string()
    };
    CreateEmbed::new()
        .title("🕵️ 盗む")
        .description(format!(
            "相手の残高の5%（最大500 AGO）を盗めます。失敗すると罰金100 AGO。\nあなたの残高: {} AGO\nクールダウン: {}\n本日の実行回数: {} / {} 回",
            fmt_thousands(balance),
            cooldown,
            status.today_count,
            status.daily_limit,
        ))
        .colour(0xE67E22)
}

pub fn steal_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "steal:target",
                CreateSelectMenuKind::User {
                    default_users: None,
                },
            )
            .placeholder("盗む相手を選んでください"),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("steal:rules")
                .label("ルール")
                .style(ButtonStyle::Secondary),
            CreateButton::new("steal:refresh")
                .label("更新")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

/// 盗みパネルを進行する（Python 版 StealView）。
pub async fn drive_steal_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    guild_id: Option<GuildId>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            let _ = crate::shared::cv2::edit_message(
                &http.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(
                    &steal_embed(data, owner),
                    &steal_components(),
                ),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "steal:rules" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .embed(
                                    CreateEmbed::new()
                                        .title("🕵️ 盗みのルール")
                                        .description(STEAL_RULES)
                                        .colour(0xE67E22),
                                )
                                .ephemeral(true),
                        ),
                    )
                    .await?;
            }
            "steal:refresh" => {
                crate::shared::cv2::respond_update(
                    &http.http,
                    &interaction,
                    &crate::shared::cv2::panel_edit_data(
                        &steal_embed(data, owner),
                        &steal_components(),
                    ),
                )
                .await?;
            }
            "steal:target" => {
                let target_id = match &interaction.data.kind {
                    serenity::ComponentInteractionDataKind::UserSelect { values } => {
                        values.first().copied()
                    }
                    _ => None,
                };
                let Some(target_id) = target_id else { continue };
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(
                            CreateInteractionResponseMessage::new().ephemeral(true),
                        ),
                    )
                    .await?;
                let (target_is_bot, in_guild) = resolve_target(http, guild_id, target_id).await;
                let text = execute_steal(data, owner, target_id.get(), target_is_bot, in_guild);
                followup_text_ephemeral(http, &interaction, &text).await?;
                let _ = crate::shared::cv2::edit_message(
                    &http.http,
                    message.channel_id,
                    message.id,
                    &crate::shared::cv2::panel_edit_data(
                        &steal_embed(data, owner),
                        &steal_components(),
                    ),
                )
                .await;
            }
            _ => {}
        }
    }
}

/// 対象ユーザーの Bot 判定と同ギルド判定を解決する。
async fn resolve_target(
    http: &serenity::Context,
    guild_id: Option<GuildId>,
    target_id: UserId,
) -> (bool, bool) {
    let mut is_bot = false;
    if let Ok(user) = target_id.to_user(http).await {
        is_bot = user.bot;
    }
    let in_guild = match guild_id {
        Some(guild_id) => guild_id.member(http, target_id).await.is_ok(),
        None => false,
    };
    (is_bot, in_guild)
}

/// /steal: 盗みパネルを開く（Python 版 general:steal の代替入口）。
#[poise::command(slash_command)]
pub async fn steal(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let reply = ctx
        .send(
            CreateReply::default()
                .embed(steal_embed(data, owner))
                .components(steal_components()),
        )
        .await?;
    let message = reply.message().await?.into_owned();
    drive_steal_panel(&ctx, data, message, owner, ctx.guild_id()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steal_state_roundtrip_keeps_cooldown() {
        let path =
            std::env::temp_dir().join(format!("agobot-steal-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = StealFeature::load_from(path.clone(), StdRng::seed_from_u64(3));
        let mut reservation = feature
            .store
            .reserve("1", "2", 1_700_000_000.0)
            .expect("reserve");
        feature.store.commit_reservation(&mut reservation);
        feature.sync();
        let reloaded = StealFeature::load_from(path, StdRng::seed_from_u64(3));
        assert!(
            reloaded
                .store
                .target_cooldown_remaining("2", 1_700_000_000.0)
                > 0.0
        );
    }
}
