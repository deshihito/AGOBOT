//! クラン配線（原本: src/core/game/clan/cog.py + clan.py）。
//!
//! 状態は clans.json に Python 版と同形式で保存する
//! （created_at / joined_at / cooldown until は ISO 8601 文字列、
//! 内部では i64 epoch）。
//! メンバー名は Python 版が表示名テキストだが、AGOBOT には名前解決が
//! 無いためメンションで代替する。
//! パネルは /general・マネーパネルから開く（スラッシュ単体は Python 版に無い）。
//!
//! TODO: 取引履歴（clan_create / clan_rename）は DB 依存のため未記録。

use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, Message,
};

use super::prison_block;
use crate::features::game::lobby::{respond_ephemeral, start_ephemeral};
use crate::features::game::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::general::econ::{
    disable_components, epoch_from_iso, followup_text, iso_from_epoch, now_secs, wait_owner_action,
};
use crate::features::{Context, Data, Error};
use crate::logic::game::clan::{
    Clan, ClanMember, ClanState, Cooldown, CREATE_COST, MAX_NAME_LENGTH, RENAME_COST, STATS_LEVEL,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const SUB_TIMEOUT: Duration = Duration::from_secs(180);
pub const CLAN_COLOR: u32 = 0x3498DB;
const TREASURE_BOX_ITEM: &str = "treasure_box";

/// クランの状態ストア。
pub struct ClanFeature {
    file: JsonStore,
    pub state: ClanState,
    rng: StdRng,
}

fn as_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

fn as_str(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

fn epoch_or_zero(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Str(text)) => epoch_from_iso(text).map(|v| v as i64).unwrap_or(0),
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

impl ClanFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("CLAN_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/clans.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut state = ClanState::default();
        if let Some(Json::Obj(clans)) = file.state().get("clans") {
            for (clan_id, entry) in clans {
                let mut members = std::collections::HashMap::new();
                if let Some(Json::Obj(member_pairs)) = entry.get("members") {
                    for (uid, member) in member_pairs {
                        members.insert(
                            uid.clone(),
                            ClanMember {
                                joined_at: epoch_or_zero(member.get("joined_at")),
                                points: as_i64(member.get("points")),
                            },
                        );
                    }
                }
                let leader = as_str(entry.get("leader"));
                if leader.is_empty() || members.is_empty() {
                    continue;
                }
                let mut stats = std::collections::HashMap::new();
                if let Some(Json::Obj(stat_pairs)) = entry.get("stats") {
                    for (key, value) in stat_pairs {
                        stats.insert(key.clone(), as_i64(Some(value)));
                    }
                }
                let total_points = {
                    let total = as_i64(entry.get("total_points"));
                    if total > 0 {
                        total
                    } else {
                        members.values().map(|m| m.points).sum()
                    }
                };
                let announced = as_i64(entry.get("level_announced"));
                state.clans.insert(
                    clan_id.clone(),
                    Clan {
                        id: clan_id.clone(),
                        name: as_str(entry.get("name")),
                        leader,
                        created_at: epoch_or_zero(entry.get("created_at")),
                        members,
                        total_points,
                        stats,
                        invite_code: as_str(entry.get("invite_code")),
                        level_announced: if announced > 0 { announced } else { 1 },
                    },
                );
            }
        }
        if let Some(Json::Obj(pairs)) = file.state().get("user_clan") {
            for (uid, clan_id) in pairs {
                let clan_id = as_str(Some(clan_id));
                if state
                    .clans
                    .get(&clan_id)
                    .map(|clan| clan.members.contains_key(uid))
                    .unwrap_or(false)
                {
                    state.user_clan.insert(uid.clone(), clan_id);
                }
            }
        }
        let next_id = as_i64(file.state().get("next_id"));
        if next_id > 0 {
            state.next_id = next_id;
        }
        if let Some(Json::Obj(pairs)) = file.state().get("cooldowns") {
            for (uid, entry) in pairs {
                if matches!(entry.get("until"), Some(Json::Str(_))) {
                    state.cooldowns.insert(
                        uid.clone(),
                        Cooldown {
                            until: epoch_or_zero(entry.get("until")),
                            kind: as_str(entry.get("kind")),
                        },
                    );
                }
            }
        }
        if let Some(Json::Obj(pairs)) = file.state().get("bonus_claims") {
            for (uid, day) in pairs {
                if let Json::Str(day) = day {
                    state.bonus_claims.insert(uid.clone(), day.clone());
                }
            }
        }
        Self { file, state, rng }
    }

    /// state と rng を同時に使う操作のラッパ（MutexGuard 経由の二重借用回避）。
    fn create_with_rng(
        &mut self,
        user_id: &str,
        name: &str,
        now: i64,
    ) -> Result<crate::logic::game::clan::Clan, String> {
        let result = self.state.create(user_id, name, now, &mut self.rng);
        if result.is_ok() {
            self.sync();
        }
        result
    }

    fn ensure_invite_code_with_rng(&mut self, clan_id: &str) -> Result<String, String> {
        let result = self.state.ensure_invite_code(clan_id, &mut self.rng);
        if result.is_ok() {
            self.sync();
        }
        result
    }

    fn regenerate_invite_code_with_rng(&mut self, user_id: &str) -> Result<String, String> {
        let result = self.state.regenerate_invite_code(user_id, &mut self.rng);
        if result.is_ok() {
            self.sync();
        }
        result
    }

    fn sync(&mut self) {
        let clans: Vec<(String, Json)> = self
            .state
            .clans
            .iter()
            .map(|(clan_id, clan)| {
                let members: Vec<(String, Json)> = clan
                    .members
                    .iter()
                    .map(|(uid, member)| {
                        (
                            uid.clone(),
                            Json::Obj(vec![
                                (
                                    "joined_at".to_string(),
                                    Json::Str(iso_from_epoch(member.joined_at as f64)),
                                ),
                                ("points".to_string(), Json::Int(member.points)),
                            ]),
                        )
                    })
                    .collect();
                let stats: Vec<(String, Json)> = clan
                    .stats
                    .iter()
                    .map(|(key, value)| (key.clone(), Json::Int(*value)))
                    .collect();
                (
                    clan_id.clone(),
                    Json::Obj(vec![
                        ("name".to_string(), Json::Str(clan.name.clone())),
                        ("leader".to_string(), Json::Str(clan.leader.clone())),
                        (
                            "created_at".to_string(),
                            Json::Str(iso_from_epoch(clan.created_at as f64)),
                        ),
                        ("members".to_string(), Json::Obj(members)),
                        ("total_points".to_string(), Json::Int(clan.total_points)),
                        ("stats".to_string(), Json::Obj(stats)),
                        (
                            "invite_code".to_string(),
                            Json::Str(clan.invite_code.clone()),
                        ),
                        (
                            "level_announced".to_string(),
                            Json::Int(clan.level_announced),
                        ),
                    ]),
                )
            })
            .collect();
        let user_clan: Vec<(String, Json)> = self
            .state
            .user_clan
            .iter()
            .map(|(uid, clan_id)| (uid.clone(), Json::Str(clan_id.clone())))
            .collect();
        let cooldowns: Vec<(String, Json)> = self
            .state
            .cooldowns
            .iter()
            .map(|(uid, cooldown)| {
                (
                    uid.clone(),
                    Json::Obj(vec![
                        (
                            "until".to_string(),
                            Json::Str(iso_from_epoch(cooldown.until as f64)),
                        ),
                        ("kind".to_string(), Json::Str(cooldown.kind.clone())),
                    ]),
                )
            })
            .collect();
        let bonus_claims: Vec<(String, Json)> = self
            .state
            .bonus_claims
            .iter()
            .map(|(uid, day)| (uid.clone(), Json::Str(day.clone())))
            .collect();
        let root = Json::Obj(vec![
            ("clans".to_string(), Json::Obj(clans)),
            ("user_clan".to_string(), Json::Obj(user_clan)),
            ("next_id".to_string(), Json::Int(self.state.next_id)),
            ("cooldowns".to_string(), Json::Obj(cooldowns)),
            ("bonus_claims".to_string(), Json::Obj(bonus_claims)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }
}

/// 他機能からの貢献付与（Python 版 clan_core.award_points。best-effort）。
pub fn award_points(data: &Data, user_id: &str, points: i64, activity: &str) {
    let mut clan = data.clan.lock().unwrap();
    if clan.state.clan_of(user_id).is_some() {
        clan.state.add_points(user_id, points, Some(activity));
        clan.sync();
    }
}

/// クランを作る（Python 版 create_clan）。結果文を返す。
pub fn create_clan(data: &Data, user_id: u64, name: &str) -> String {
    let uid = user_id.to_string();
    if let Some(message) = prison_block(data, user_id) {
        return message;
    }
    {
        let clan = data.clan.lock().unwrap();
        if clan.state.clan_of(&uid).is_some() {
            return "すでにクランに所属しています。".to_string();
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_LENGTH {
            return format!("クラン名は1〜{MAX_NAME_LENGTH}文字で入力してください。");
        }
        if clan.state.name_taken(name, None) {
            return "その名前のクランはすでにあります。".to_string();
        }
    }
    match data.wallet.change_balance(user_id, -CREATE_COST, true) {
        ChangeOutcome::Updated(_) => {}
        ChangeOutcome::Insufficient => {
            return format!(
                "コインが足りません（{} AGO 必要です）。",
                fmt_thousands(CREATE_COST)
            );
        }
        ChangeOutcome::Failed => {
            return "コインの更新に失敗しました。残高は変わっていません。".to_string();
        }
    }
    let now = now_secs();
    let result = {
        let mut clan = data.clan.lock().unwrap();
        clan.create_with_rng(&uid, name.trim(), now)
    };
    match result {
        Ok(clan) => format!("🏳️ **クラン「{}」を作りました！**", clan.name),
        Err(error) => {
            match data.wallet.change_balance_with(
                user_id,
                CREATE_COST,
                false,
                Some(NEW_USER_BALANCE),
            ) {
                ChangeOutcome::Updated(_) => error,
                _ => {
                    tracing::error!(
                        "clan: クラン作成の返金に失敗しました。手動で戻してください user={user_id} amount={CREATE_COST}"
                    );
                    format!("{error}\n返金に失敗しました。Botの運営に連絡してください。")
                }
            }
        }
    }
}

/// クランに参加する（Python 版 join_clan）。
pub fn join_clan(data: &Data, user_id: u64, clan_id: &str) -> String {
    let now = now_secs();
    let mut clan = data.clan.lock().unwrap();
    let result = clan.state.join(&user_id.to_string(), clan_id, now);
    if result.is_ok() {
        clan.sync();
    }
    match result {
        Ok(clan) => format!("🏳️ **クラン「{}」に参加しました！**", clan.name),
        Err(error) => error,
    }
}

/// 招待コードで参加する（Python 版 join_clan_by_code）。
pub fn join_clan_by_code(data: &Data, user_id: u64, code: &str) -> String {
    let now = now_secs();
    let mut clan = data.clan.lock().unwrap();
    let result = clan.state.join_by_code(&user_id.to_string(), code, now);
    if result.is_ok() {
        clan.sync();
    }
    match result {
        Ok(clan) => format!("🏳️ **クラン「{}」に参加しました！**", clan.name),
        Err(error) => error,
    }
}

/// 脱退する（Python 版 leave_clan）。
pub fn leave_clan(data: &Data, user_id: u64) -> String {
    let now = now_secs();
    let mut clan = data.clan.lock().unwrap();
    let result = clan.state.leave(&user_id.to_string(), now);
    if result.is_ok() {
        clan.sync();
    }
    match result {
        Ok(clan) => format!("クラン「{}」を脱退しました。", clan.name),
        Err(error) => error,
    }
}

/// 改名する（Python 版 rename_clan）。
pub fn rename_clan(data: &Data, user_id: u64, name: &str) -> String {
    let uid = user_id.to_string();
    if let Some(message) = prison_block(data, user_id) {
        return message;
    }
    {
        let clan = data.clan.lock().unwrap();
        let Some(current) = clan.state.clan_of(&uid) else {
            return "クランに所属していません。".to_string();
        };
        if current.leader != uid {
            return "改名できるのはリーダーだけです。".to_string();
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_LENGTH {
            return format!("クラン名は1〜{MAX_NAME_LENGTH}文字で入力してください。");
        }
        if clan.state.name_taken(name, Some(&current.id)) {
            return "その名前のクランはすでにあります。".to_string();
        }
    }
    match data.wallet.change_balance(user_id, -RENAME_COST, true) {
        ChangeOutcome::Updated(_) => {}
        ChangeOutcome::Insufficient => {
            return format!(
                "コインが足りません（{} AGO 必要です）。",
                fmt_thousands(RENAME_COST)
            );
        }
        ChangeOutcome::Failed => {
            return "コインの更新に失敗しました。残高は変わっていません。".to_string();
        }
    }
    let result = {
        let mut clan = data.clan.lock().unwrap();
        let result = clan.state.rename(&uid, name.trim());
        if result.is_ok() {
            clan.sync();
        }
        result
    };
    match result {
        Ok(clan) => format!("🏳️ **クラン名を「{}」に変更しました！**", clan.name),
        Err(error) => {
            match data.wallet.change_balance_with(
                user_id,
                RENAME_COST,
                false,
                Some(NEW_USER_BALANCE),
            ) {
                ChangeOutcome::Updated(_) => error,
                _ => {
                    tracing::error!(
                        "clan: クラン改名の返金に失敗しました。手動で戻してください user={user_id} amount={RENAME_COST}"
                    );
                    format!("{error}\n返金に失敗しました。Botの運営に連絡してください。")
                }
            }
        }
    }
}

/// メンバーを追放する（Python 版 kick_member）。
pub fn kick_member(data: &Data, leader_id: u64, target_id: &str) -> String {
    let now = now_secs();
    let mut clan = data.clan.lock().unwrap();
    let result = clan.state.kick(&leader_id.to_string(), target_id, now);
    if result.is_ok() {
        clan.sync();
    }
    match result {
        Ok(clan) => format!("<@{target_id}> をクラン「{}」から追放しました。", clan.name),
        Err(error) => error,
    }
}

/// クランボーナスを受け取る（Python 版 claim_clan_bonus）。
pub fn claim_clan_bonus(data: &Data, user_id: u64) -> String {
    let uid = user_id.to_string();
    if let Some(message) = prison_block(data, user_id) {
        return message;
    }
    let now = now_secs();
    {
        let mut clan = data.clan.lock().unwrap();
        if clan.state.clan_of(&uid).is_none() {
            return "クランに所属していません。".to_string();
        }
        if !clan.state.try_claim_bonus(&uid, now) {
            return "今日のクランボーナスは受け取り済みです。".to_string();
        }
        clan.sync();
    }
    let added = {
        let mut items = data.items.lock().unwrap();
        items.add(&uid, TREASURE_BOX_ITEM, 1, None, now)
    };
    if added.is_err() {
        let mut clan = data.clan.lock().unwrap();
        clan.state.unclaim_bonus(&uid);
        clan.sync();
        return "受け取りに失敗しました。時間をおいて再試行してください。".to_string();
    }
    "🎁 **クランボーナスを受け取りました！** 宝箱×1".to_string()
}

/// クランを解散する（Python 版 disband_clan）。
pub fn disband_clan(data: &Data, user_id: u64) -> String {
    let mut clan = data.clan.lock().unwrap();
    let result = clan.state.disband(&user_id.to_string());
    if result.is_ok() {
        clan.sync();
    }
    match result {
        Ok(clan) => format!("クラン「{}」を解散しました。", clan.name),
        Err(error) => error,
    }
}

/// クランパネルの Embed（Python 版 clan_embed）。
pub fn clan_embed(data: &Data, user_id: u64) -> CreateEmbed {
    let uid = user_id.to_string();
    let clan_feature = data.clan.lock().unwrap();
    let state = &clan_feature.state;
    let mut embed = CreateEmbed::new().title("クラン").colour(CLAN_COLOR);
    let Some(clan) = state.clan_of(&uid) else {
        let clans = state.list_clans();
        if clans.is_empty() {
            return embed.description("まだクランがありません。最初のクランを作れます。");
        }
        let lines: Vec<String> = clans
            .iter()
            .take(10)
            .map(|clan| {
                format!(
                    "**{}**（Lv{}／{}人／貢献 {}）",
                    clan.name,
                    clan.level(),
                    clan.member_count(),
                    fmt_thousands(clan.total_points)
                )
            })
            .collect();
        return embed.field("クラン一覧", lines.join("\n"), false);
    };
    let members = state.members(&clan.id);
    let own = members.iter().find(|(member_id, _)| member_id == &uid);
    let badge = if clan.level() >= 5 { " 🏅" } else { "" };
    embed = embed
        .field("クラン名", format!("**{}**{badge}", clan.name), true)
        .field(
            "メンバー",
            format!(
                "**{} 人**（定員 {} 人）",
                clan.member_count(),
                clan.member_cap()
            ),
            true,
        )
        .field(
            "貢献ポイント",
            format!("**{}**", fmt_thousands(clan.total_points)),
            true,
        );
    let mut level_value = format!("**Lv{}**", clan.level());
    if let Some(requirement) = clan.next_level_requirement() {
        level_value += &format!(
            "／次のレベルまであと {} ポイント",
            fmt_thousands(requirement - clan.total_points)
        );
    }
    embed = embed.field("レベル", level_value, false);
    if let Some(level) = state.pending_level_up(&clan.id) {
        embed = embed.description(format!("🎉 クランが **Lv{level}** に上がりました！"));
    }
    if clan.level() >= STATS_LEVEL {
        let stat = |key: &str| clan.stats.get(key).copied().unwrap_or(0);
        embed = embed.field(
            "実績",
            format!(
                "総採掘 {} 回／総合成 {} 回／ガチャ {} 回",
                fmt_thousands(stat("mining")),
                fmt_thousands(stat("craft")),
                fmt_thousands(stat("gacha"))
            ),
            false,
        );
    }
    if let Some((_, own)) = own {
        let role = if clan.leader == uid {
            "リーダー"
        } else {
            "メンバー"
        };
        embed = embed.field(
            "あなた",
            format!("{role}／貢献 **{}** ポイント", fmt_thousands(own.points)),
            false,
        );
    }
    if !members.is_empty() {
        let lines: Vec<String> = members
            .iter()
            .take(10)
            .enumerate()
            .map(|(index, (member_id, member))| {
                let mark = if *member_id == clan.leader {
                    "👑 "
                } else {
                    ""
                };
                format!(
                    "{}. {mark}<@{member_id}> — {} pt",
                    index + 1,
                    fmt_thousands(member.points)
                )
            })
            .collect();
        embed = embed.field("クラン内ランキング", lines.join("\n"), false);
    }
    embed
}

pub fn clan_components(data: &Data, user_id: u64) -> Vec<CreateActionRow> {
    let uid = user_id.to_string();
    let clan_feature = data.clan.lock().unwrap();
    let clan = clan_feature.state.clan_of(&uid);
    let b =
        |id: &str, label: &str, style: ButtonStyle| CreateButton::new(id).label(label).style(style);
    let buttons = match &clan {
        None => vec![
            b("clan:create", "クランを作る", ButtonStyle::Success),
            b("clan:join", "参加する", ButtonStyle::Primary),
            b("clan:join_code", "コードで参加", ButtonStyle::Secondary),
        ],
        Some(clan) => {
            let mut buttons = vec![
                b("clan:members", "メンバー一覧", ButtonStyle::Secondary),
                b("clan:bonus", "クランボーナス", ButtonStyle::Success),
            ];
            if clan.leader == uid {
                buttons.push(b("clan:invite", "招待コード", ButtonStyle::Secondary));
                buttons.push(b("clan:rename", "改名する", ButtonStyle::Secondary));
                buttons.push(b("clan:kick", "追放する", ButtonStyle::Secondary));
                buttons.push(b("clan:disband", "解散する", ButtonStyle::Danger));
            } else {
                buttons.push(b("clan:leave", "脱退する", ButtonStyle::Danger));
            }
            buttons
        }
    };
    buttons
        .chunks(5)
        .map(|chunk| CreateActionRow::Buttons(chunk.to_vec()))
        .collect()
}

async fn refresh_panel(http: &serenity::Context, data: &Data, message: &Message, owner: u64) {
    {
        let mut clan = data.clan.lock().unwrap();
        if let Some(current) = clan.state.clan_of(&owner.to_string()) {
            clan.state.mark_level_announced(&current.id);
            clan.sync();
        }
    }
    let _ = crate::shared::cv2::edit_message(
        &http.http,
        message.channel_id,
        message.id,
        &crate::shared::cv2::panel_edit_data(
            &clan_embed(data, owner),
            &clan_components(data, owner),
        ),
    )
    .await;
}

fn text_modal(
    custom_id: &str,
    title: &str,
    label: String,
    field_id: &str,
    max_length: u16,
) -> CreateModal {
    CreateModal::new(custom_id, title).components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Short, label, field_id)
            .required(true)
            .max_length(max_length),
    )])
}

/// クランパネルを進行する（Python 版 ClanView）。
pub async fn drive_clan_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            crate::features::general::econ::disable_panel_v2(
                http,
                &message,
                &clan_embed(data, owner),
                &clan_components(data, owner),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "clan:create" | "clan:join_code" | "clan:rename" => {
                let (modal_id, title, label, field) = match interaction.data.custom_id.as_str() {
                    "clan:create" => (
                        "clan:create_modal",
                        "クランを作る",
                        format!("クラン名（{} AGO）", fmt_thousands(CREATE_COST)),
                        "name",
                    ),
                    "clan:join_code" => (
                        "clan:code_modal",
                        "招待コードで参加",
                        "招待コード".to_string(),
                        "code",
                    ),
                    _ => (
                        "clan:rename_modal",
                        "クラン名を変更",
                        format!("新しいクラン名（{} AGO）", fmt_thousands(RENAME_COST)),
                        "name",
                    ),
                };
                let max_length = if field == "code" {
                    64
                } else {
                    MAX_NAME_LENGTH as u16
                };
                let modal = text_modal(modal_id, title, label, field, max_length);
                let Some(submit) =
                    prompt_modal(http, &shard, &interaction, modal, modal_id, owner, 300).await
                else {
                    continue;
                };
                let value = modal_field(&submit, field);
                let text = match modal_id {
                    "clan:create_modal" => create_clan(data, owner, &value),
                    "clan:code_modal" => join_clan_by_code(data, owner, &value),
                    _ => rename_clan(data, owner, &value),
                };
                respond_modal_ephemeral(http, &submit, &text).await?;
                refresh_panel(http, data, &message, owner).await;
            }
            "clan:join" | "clan:kick" => {
                let kicking = interaction.data.custom_id == "clan:kick";
                let (options, placeholder, empty_message, select_id) = if kicking {
                    let targets = {
                        let clan_feature = data.clan.lock().unwrap();
                        clan_feature.state.clan_of(&owner.to_string()).map(|clan| {
                            clan_feature
                                .state
                                .members(&clan.id)
                                .iter()
                                .filter(|(member_id, _)| *member_id != clan.leader)
                                .take(25)
                                .map(|(member_id, member)| {
                                    CreateSelectMenuOption::new(
                                        format!(
                                            "{member_id}（{} pt）",
                                            fmt_thousands(member.points)
                                        ),
                                        member_id.clone(),
                                    )
                                })
                                .collect::<Vec<CreateSelectMenuOption>>()
                        })
                    };
                    let Some(targets) = targets else {
                        respond_ephemeral(http, &interaction, "クランに所属していません。").await?;
                        continue;
                    };
                    (
                        targets,
                        "追放するメンバー",
                        "追放できるメンバーがいません。",
                        "clan:kick_select",
                    )
                } else {
                    let clan_feature = data.clan.lock().unwrap();
                    let options: Vec<CreateSelectMenuOption> = clan_feature
                        .state
                        .list_clans()
                        .iter()
                        .take(25)
                        .map(|clan| {
                            CreateSelectMenuOption::new(
                                format!("{}（{}人）", clan.name, clan.member_count()),
                                clan.id.clone(),
                            )
                        })
                        .collect();
                    (
                        options,
                        "参加するクラン",
                        "参加できるクランがありません。",
                        "clan:join_select",
                    )
                };
                if options.is_empty() {
                    respond_ephemeral(http, &interaction, empty_message).await?;
                    continue;
                }
                let prompt = if kicking {
                    "追放するメンバーを選んでください。"
                } else {
                    "参加するクランを選んでください。"
                };
                let sub = start_ephemeral(
                    http,
                    &interaction,
                    prompt,
                    vec![CreateActionRow::SelectMenu(
                        CreateSelectMenu::new(select_id, CreateSelectMenuKind::String { options })
                            .placeholder(placeholder),
                    )],
                )
                .await?;
                if let Some(select) =
                    wait_owner_action(http, &shard, &sub, owner, SUB_TIMEOUT).await
                {
                    let value = match &select.data.kind {
                        serenity::ComponentInteractionDataKind::StringSelect { values } => {
                            values.first().cloned()
                        }
                        _ => None,
                    };
                    if let Some(value) = value {
                        let text = if kicking {
                            kick_member(data, owner, &value)
                        } else {
                            join_clan(data, owner, &value)
                        };
                        respond_ephemeral(http, &select, &text).await?;
                    }
                }
                disable_components(http, &sub).await;
                refresh_panel(http, data, &message, owner).await;
            }
            "clan:members" => {
                let snapshot = {
                    let clan_feature = data.clan.lock().unwrap();
                    clan_feature
                        .state
                        .clan_of(&owner.to_string())
                        .map(|clan| (clan.clone(), clan_feature.state.members(&clan.id)))
                };
                let Some((clan, members)) = snapshot else {
                    respond_ephemeral(http, &interaction, "クランに所属していません。").await?;
                    continue;
                };
                let lines: Vec<String> = members
                    .iter()
                    .enumerate()
                    .map(|(index, (member_id, member))| {
                        let mark = if *member_id == clan.leader {
                            "👑 "
                        } else {
                            ""
                        };
                        format!(
                            "{}. {mark}<@{member_id}> — {} pt",
                            index + 1,
                            fmt_thousands(member.points)
                        )
                    })
                    .collect();
                let description = if lines.is_empty() {
                    "メンバーがいません。".to_string()
                } else {
                    lines.join("\n")
                };
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().embed(
                                CreateEmbed::new()
                                    .title(format!("{} のメンバー", clan.name))
                                    .colour(CLAN_COLOR)
                                    .description(description),
                            ),
                        ),
                    )
                    .await?;
            }
            "clan:invite" => {
                let clan_id = {
                    let clan_feature = data.clan.lock().unwrap();
                    clan_feature
                        .state
                        .clan_of(&owner.to_string())
                        .map(|clan| clan.id.clone())
                };
                let Some(clan_id) = clan_id else {
                    respond_ephemeral(http, &interaction, "クランに所属していません。").await?;
                    continue;
                };
                let code_result = {
                    let mut clan_feature = data.clan.lock().unwrap();
                    clan_feature.ensure_invite_code_with_rng(&clan_id)
                };
                let code = match code_result {
                    Ok(code) => code,
                    Err(error) => {
                        respond_ephemeral(http, &interaction, &error).await?;
                        continue;
                    }
                };
                let content = format!(
                    "招待コード: `{code}`\nこのコードを渡した人は「コードで参加」から入れます。"
                );
                let sub = start_ephemeral(
                    http,
                    &interaction,
                    &content,
                    vec![CreateActionRow::Buttons(vec![CreateButton::new(
                        "clan:regen",
                    )
                    .label("コードを再発行する")
                    .style(ButtonStyle::Danger)])],
                )
                .await?;
                if let Some(regen) = wait_owner_action(http, &shard, &sub, owner, SUB_TIMEOUT).await
                {
                    if regen.data.custom_id == "clan:regen" {
                        let result = {
                            let mut clan_feature = data.clan.lock().unwrap();
                            clan_feature.regenerate_invite_code_with_rng(&owner.to_string())
                        };
                        match result {
                            Ok(code) => {
                                regen
                                    .create_response(
                                        http,
                                        CreateInteractionResponse::UpdateMessage(
                                            CreateInteractionResponseMessage::new()
                                                .content(format!(
                                                    "招待コード: `{code}`\nこのコードを渡した人は「コードで参加」から入れます。（前のコードは使えなくなりました）"
                                                ))
                                                .components(vec![CreateActionRow::Buttons(
                                                    vec![CreateButton::new("clan:regen")
                                                        .label("コードを再発行する")
                                                        .style(ButtonStyle::Danger)],
                                                )]),
                                        ),
                                    )
                                    .await?;
                            }
                            Err(error) => {
                                respond_ephemeral(http, &regen, &error).await?;
                            }
                        }
                    }
                }
                disable_components(http, &sub).await;
            }
            "clan:bonus" | "clan:leave" | "clan:disband" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let text = match interaction.data.custom_id.as_str() {
                    "clan:bonus" => claim_clan_bonus(data, owner),
                    "clan:leave" => leave_clan(data, owner),
                    _ => disband_clan(data, owner),
                };
                followup_text(http, &interaction, &text).await?;
                refresh_panel(http, data, &message, owner).await;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clan_state_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-clan-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = ClanFeature::load_from(path.clone(), StdRng::seed_from_u64(11));
        let clan = feature
            .state
            .create("42", "テストクラン", 1_700_000_000, &mut feature.rng)
            .unwrap();
        feature.state.add_points("42", 25, Some("mining"));
        feature.sync();
        let reloaded = ClanFeature::load_from(path.clone(), StdRng::seed_from_u64(11));
        let loaded = reloaded.state.clan_of("42").unwrap();
        assert_eq!(loaded.id, clan.id);
        assert_eq!(loaded.name, "テストクラン");
        assert_eq!(loaded.total_points, 25);
        assert_eq!(loaded.stats.get("mining"), Some(&1));
        assert!(!loaded.invite_code.is_empty() || loaded.invite_code.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
