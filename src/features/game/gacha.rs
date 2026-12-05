//! ガチャ配線（原本: src/core/game/gacha/cog.py + gacha.py）。
//!
//! 状態は gacha.json に Python 版と同形式で保存する
//! （users → {owned, party, total_pulls, pity}）。
//! パネルは /general・マネーパネルから開く（スラッシュ単体は Python 版に無い）。
//!
//! TODO: 取引履歴（gacha / gacha_dup）は DB 依存のため未記録。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, Message,
};

use super::clan;
use super::prison_block;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::general::econ::{disable_components, followup_text, wait_owner_action};
use crate::features::{Data, Error};
use crate::logic::game::clan::POINTS_GACHA_PER_PULL;
use crate::logic::game::gacha::{
    character_by_id, character_line, roll_pulls, Character, GachaCollection, GachaUser, Rarity,
    CHARACTERS, PARTY_MAX, PITY_LIMIT, SINGLE_PRICE, TEN_COUNT, TEN_PRICE,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const PARTY_TIMEOUT: Duration = Duration::from_secs(180);
pub const GACHA_COLOR: u32 = 0xE67E22;

/// ガチャの状態ストア。
pub struct GachaFeature {
    file: JsonStore,
    pub collection: GachaCollection,
    rng: StdRng,
}

fn as_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

impl GachaFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("GACHA_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/gacha.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut collection = GachaCollection::default();
        if let Some(Json::Obj(users)) = file.state().get("users") {
            for (uid, entry) in users {
                let mut owned_raw: HashMap<String, i64> = HashMap::new();
                if let Some(Json::Obj(owned)) = entry.get("owned") {
                    for (char_id, count) in owned {
                        owned_raw.insert(char_id.clone(), as_i64(Some(count)));
                    }
                }
                let party_raw: Vec<String> = match entry.get("party") {
                    Some(Json::Arr(items)) => items
                        .iter()
                        .filter_map(|item| match item {
                            Json::Str(text) => Some(text.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let user = GachaUser::sanitized(
                    owned_raw,
                    party_raw,
                    as_i64(entry.get("total_pulls")),
                    as_i64(entry.get("pity")),
                );
                collection.users.insert(uid.clone(), user);
            }
        }
        Self {
            file,
            collection,
            rng,
        }
    }

    /// 抽選＋天井/累計の更新（state と rng の同時借用を impl 内に閉じる）。
    fn roll_with_rng(
        &mut self,
        uid: &str,
        count: i64,
    ) -> (Vec<&'static crate::logic::game::gacha::Character>, i64) {
        let pity = self.collection.pity(uid);
        let (rolls, new_pity) = roll_pulls(&mut self.rng, count, pity);
        self.collection.set_pity(uid, new_pity);
        self.collection.record_pulls(uid, count);
        (rolls, new_pity)
    }

    fn sync(&mut self) {
        let users: Vec<(String, Json)> = self
            .collection
            .users
            .iter()
            .map(|(uid, user)| {
                let owned: Vec<(String, Json)> = user
                    .owned
                    .iter()
                    .map(|(char_id, count)| (char_id.clone(), Json::Int(*count)))
                    .collect();
                let party: Vec<Json> = user.party.iter().map(|id| Json::Str(id.clone())).collect();
                (
                    uid.clone(),
                    Json::Obj(vec![
                        ("owned".to_string(), Json::Obj(owned)),
                        ("party".to_string(), Json::Arr(party)),
                        ("total_pulls".to_string(), Json::Int(user.total_pulls)),
                        ("pity".to_string(), Json::Int(user.pity)),
                    ]),
                )
            })
            .collect();
        let root = Json::Obj(vec![("users".to_string(), Json::Obj(users))]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }
}

/// 編成ボーナス用の編成レアリティ点合計（採掘から使う）。
pub fn party_power(data: &Data, user_id: u64) -> i64 {
    let gacha = data.gacha.lock().unwrap();
    gacha.collection.party_power(&user_id.to_string())
}

/// ガチャを引く（Python 版 execute_pull）。結果文を返す。
pub fn execute_pull(data: &Data, user_id: u64, count: i64) -> String {
    let uid = user_id.to_string();
    if let Some(message) = prison_block(data, user_id) {
        return message;
    }
    let price = if count == 1 {
        SINGLE_PRICE
    } else if count == TEN_COUNT {
        TEN_PRICE
    } else {
        return "回数が不正です。".to_string();
    };
    let mut balance = match data.wallet.change_balance(user_id, -price, true) {
        ChangeOutcome::Updated(balance) => balance,
        ChangeOutcome::Insufficient => {
            return format!(
                "コインが足りません（{} AGO 必要です）。",
                fmt_thousands(price)
            );
        }
        ChangeOutcome::Failed => {
            return "コインの更新に失敗しました。残高は変わっていません。".to_string();
        }
    };
    {
        let mut gacha = data.gacha.lock().unwrap();
        let (rolls, _new_pity) = gacha.roll_with_rng(&uid, count);
        let rolls: Vec<Character> = rolls.into_iter().copied().collect();
        // かぶり判定は Python 版どおり1体ずつ（同回内のかぶりも変換する）。
        let mut lines = vec!["🎰 **ガチャ結果**".to_string()];
        let mut dup_coins = 0i64;
        for character in &rolls {
            if gacha.collection.count_of(&uid, character.id) > 0 {
                let coins = character.rarity.duplicate_coins();
                dup_coins += coins;
                lines.push(format!(
                    "{} — かぶり（{} AGOに変換）",
                    character_line(character),
                    fmt_thousands(coins)
                ));
            } else {
                gacha.collection.add(&uid, character.id);
                lines.push(format!("{} — **NEW!**", character_line(character)));
            }
        }
        gacha.sync();
        for _ in 0..count {
            clan::award_points(data, &uid, POINTS_GACHA_PER_PULL, "gacha");
        }
        if dup_coins > 0 {
            match data
                .wallet
                .change_balance_with(user_id, dup_coins, false, Some(NEW_USER_BALANCE))
            {
                ChangeOutcome::Updated(new_balance) => balance = new_balance,
                _ => {
                    tracing::error!(
                        "gacha: かぶり変換コインの付与に失敗しました。手動で戻してください user={user_id} amount={dup_coins}"
                    );
                    lines.push(
                        "⚠️ かぶり変換コインの付与に失敗しました。Botの運営に連絡してください。"
                            .to_string(),
                    );
                }
            }
        }
        lines.push(format!("残高: {} AGO", fmt_thousands(balance)));
        lines.join("\n")
    }
}

/// サマリ Embed（Python 版 summary_embed）。
pub fn summary_embed(data: &Data, user_id: u64) -> CreateEmbed {
    let uid = user_id.to_string();
    let gacha = data.gacha.lock().unwrap();
    let owned = gacha.collection.owned(&uid);
    let kinds = owned.len();
    let total: i64 = owned.values().sum();
    let mut embed = CreateEmbed::new()
        .title("ガチャ")
        .colour(GACHA_COLOR)
        .field(
            "コレクション",
            format!("**{kinds} / {} 種**（全 {total} 体）", CHARACTERS.len()),
            true,
        )
        .field(
            "累計",
            format!("**{} 回**", gacha.collection.total_pulls(&uid)),
            true,
        );
    let party = gacha.collection.party(&uid);
    if !party.is_empty() {
        let lines: Vec<String> = party
            .iter()
            .filter_map(|id| character_by_id(id))
            .map(character_line)
            .collect();
        if !lines.is_empty() {
            embed = embed.field("編成", lines.join("\n"), false);
        }
    }
    embed
}

/// コレクション Embed（Python 版 collection_embed）。
pub fn collection_embed(data: &Data, user_id: u64) -> CreateEmbed {
    let uid = user_id.to_string();
    let gacha = data.gacha.lock().unwrap();
    let owned = gacha.collection.owned(&uid);
    let remaining = PITY_LIMIT - gacha.collection.pity(&uid);
    let pity_line = format!("天井まで あと{remaining}回");
    let mut embed = CreateEmbed::new().title("コレクション").colour(GACHA_COLOR);
    if owned.is_empty() {
        return embed.description(format!("まだキャラを持っていません。\n{pity_line}"));
    }
    embed = embed.footer(serenity::CreateEmbedFooter::new(pity_line));
    for rarity in [Rarity::Ssr, Rarity::Sr, Rarity::R, Rarity::N] {
        let mut chars: Vec<&Character> = owned
            .keys()
            .filter_map(|id| character_by_id(id))
            .filter(|c| c.rarity == rarity)
            .collect();
        if chars.is_empty() {
            continue;
        }
        chars.sort_by_key(|c| c.name);
        let lines: Vec<String> = chars
            .iter()
            .map(|c| format!("{} ×{}", character_line(c), owned[c.id]))
            .collect();
        embed = embed.field(rarity.label(), lines.join("\n"), false);
    }
    embed
}

pub fn gacha_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("gacha:pull1")
            .label(format!("1回引く（{} AGO）", fmt_thousands(SINGLE_PRICE)))
            .style(ButtonStyle::Success),
        CreateButton::new("gacha:pull10")
            .label(format!("10連（{} AGO）", fmt_thousands(TEN_PRICE)))
            .style(ButtonStyle::Primary),
        CreateButton::new("gacha:collection")
            .label("コレクション")
            .style(ButtonStyle::Secondary),
        CreateButton::new("gacha:party")
            .label("編成する")
            .style(ButtonStyle::Secondary),
    ])]
}

/// 編成セレクトの選択肢（編成中を先頭、レアリティ降順、名前順。25件上限）。
fn party_options(data: &Data, user_id: u64) -> Vec<CreateSelectMenuOption> {
    let uid = user_id.to_string();
    let gacha = data.gacha.lock().unwrap();
    let owned = gacha.collection.owned(&uid);
    let party = gacha.collection.party(&uid);
    let mut chars: Vec<&Character> = owned.keys().filter_map(|id| character_by_id(id)).collect();
    let rarity_rank = |r: Rarity| match r {
        Rarity::Ssr => 3,
        Rarity::Sr => 2,
        Rarity::R => 1,
        Rarity::N => 0,
    };
    chars.sort_by(|a, b| {
        let a_in = party.iter().any(|id| id == a.id);
        let b_in = party.iter().any(|id| id == b.id);
        b_in.cmp(&a_in)
            .then(rarity_rank(b.rarity).cmp(&rarity_rank(a.rarity)))
            .then(a.name.cmp(b.name))
    });
    chars
        .iter()
        .take(25)
        .map(|c| {
            CreateSelectMenuOption::new(format!("{}（{}）", c.name, c.rarity.label()), c.id)
                .default_selection(party.iter().any(|id| id == c.id))
        })
        .collect()
}

/// 編成パネル（ephemeral）を開いて進行する（Python 版 PartyView）。
pub async fn drive_party_panel(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    owner: u64,
) -> Result<(), Error> {
    let uid = owner.to_string();
    let owned_count = {
        let gacha = data.gacha.lock().unwrap();
        gacha.collection.owned(&uid).len()
    };
    if owned_count == 0 {
        source
            .respond_ephemeral(http, "所持キャラがいません。先にガチャを引いてください。")
            .await?;
        return Ok(());
    }
    let options = party_options(data, owner);
    let Some(message) = source
        .respond_with(
            http,
            Some("編成するキャラを選んでください（最大3体）。".to_string()),
            None,
            vec![CreateActionRow::SelectMenu(
                CreateSelectMenu::new(
                    "gacha:party_select",
                    CreateSelectMenuKind::String { options },
                )
                .placeholder("編成するキャラ（最大3体）")
                .min_values(0)
                .max_values(PARTY_MAX as u8),
            )],
            Vec::new(),
            true,
        )
        .await
    else {
        return Ok(());
    };
    let shard = http.shard.clone();
    let Some(select) = wait_owner_action(http, &shard, &message, owner, PARTY_TIMEOUT).await else {
        disable_components(http, &message).await;
        return Ok(());
    };
    let values: Vec<String> = match &select.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    };
    let refs: Vec<&str> = values.iter().map(|v| v.as_str()).collect();
    let result = {
        let mut gacha = data.gacha.lock().unwrap();
        let result = gacha.collection.set_party(&uid, &refs);
        if result.is_ok() {
            gacha.sync();
        }
        result
    };
    match result {
        Ok(_) => respond_ephemeral(http, &select, "編成を保存しました。").await?,
        Err(error) => respond_ephemeral(http, &select, &error).await?,
    }
    disable_components(http, &message).await;
    Ok(())
}

/// ガチャパネルを進行する（Python 版 GachaView）。
pub async fn drive_gacha_panel(
    http: &serenity::Context,
    data: &Data,
    message: Message,
    owner: u64,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            crate::features::general::econ::disable_panel_v2(
                http,
                &message,
                &summary_embed(data, owner),
                &gacha_components(),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "gacha:pull1" | "gacha:pull10" => {
                let count = if interaction.data.custom_id == "gacha:pull1" {
                    1
                } else {
                    TEN_COUNT
                };
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let text = execute_pull(data, owner, count);
                followup_text(http, &interaction, &text).await?;
                let _ = crate::shared::cv2::edit_message(
                    &http.http,
                    message.channel_id,
                    message.id,
                    &crate::shared::cv2::panel_edit_data(
                        &summary_embed(data, owner),
                        &gacha_components(),
                    ),
                )
                .await;
            }
            "gacha:collection" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .embed(collection_embed(data, owner)),
                        ),
                    )
                    .await?;
            }
            "gacha:party" => {
                drive_party_panel(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    owner,
                )
                .await?;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gacha_state_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-gacha-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = GachaFeature::load_from(path.clone(), StdRng::seed_from_u64(9));
        feature.collection.add("42", CHARACTERS[0].id);
        feature.collection.add("42", CHARACTERS[0].id);
        feature.collection.record_pulls("42", 2);
        feature.sync();
        let reloaded = GachaFeature::load_from(path.clone(), StdRng::seed_from_u64(9));
        assert_eq!(reloaded.collection.count_of("42", CHARACTERS[0].id), 2);
        assert_eq!(reloaded.collection.total_pulls("42"), 2);
        let _ = std::fs::remove_file(&path);
    }
}
