//! 採掘配線（原本: src/core/game/mining.py +
//! src/core/general/circulation/cog.py の show_mining / execute_mining /
//! MiningView）。
//!
//! 状態は mining.json に Python 版と同形式で保存する
//! （時刻は ISO 8601 文字列、内部では f64 epoch）。
//! 産出は経済プール（GamblingFeature の pool）から支払う。
//! パネルは /general・マネーパネルから開く（スラッシュ単体は Python 版に無い）。
//!
//! TODO: 取引履歴（mining_reward）は DB 依存のため未記録。

use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, Message,
};

use super::econ::{epoch_from_iso, iso_from_epoch, now_epoch, now_secs, wait_owner_action};
use crate::features::game::clan;
use crate::features::game::gacha;
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::game::clan::POINTS_MINING;
use crate::logic::game::gacha::PARTY_BONUS_RATE_PER_POINT;
use crate::logic::game::hub::prison::format_remaining;
use crate::logic::game::mining::{MiningState, MiningUser};
use crate::logic::general::items::{
    DIRECT_DIG_EFFECT, MINING_BOOST_EFFECT, MINING_NO_FAIL_EFFECT, PRISON_MINER_ITEM,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::logic::support::messages::circulation_action_failed;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(180);
pub const MINING_COLOR: u32 = 0xE67E22;

/// 採掘の状態ストア。
pub struct MiningFeature {
    file: JsonStore,
    pub state: MiningState,
    rng: StdRng,
}

fn iso_or_null(value: Option<f64>) -> Json {
    match value {
        Some(epoch) => Json::Str(iso_from_epoch(epoch)),
        None => Json::Null,
    }
}

fn epoch_or_none(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Str(text)) => epoch_from_iso(text),
        Some(Json::Int(n)) => Some(*n as f64),
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    }
}

fn as_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

fn as_f64(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Int(n)) => *n as f64,
        Some(Json::Num(n)) => *n,
        _ => 0.0,
    }
}

impl MiningFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("MINING_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/mining.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut state = MiningState::default();
        if let Some(Json::Obj(users)) = file.state().get("users") {
            for (uid, entry) in users {
                let user = MiningUser {
                    last: epoch_or_none(entry.get("last")),
                    session_left: as_i64(entry.get("session_left")),
                    direct: matches!(entry.get("direct"), Some(Json::Bool(true))),
                    last_dig: epoch_or_none(entry.get("last_dig")),
                    session_debt: as_f64(entry.get("session_debt")),
                    ready_at: epoch_or_none(entry.get("ready_at")),
                };
                state.users.insert(uid.clone(), user);
            }
        }
        Self { file, state, rng }
    }

    /// セッション開始（state と rng の同時借用を impl 内に閉じる）。
    fn start_session_with_rng(&mut self, uid: &str, now: f64, direct: bool) -> Result<i64, String> {
        self.state.start_session(uid, now, direct, &mut self.rng)
    }

    /// 1掘り実行（同上）。
    fn dig_with_rng(
        &mut self,
        uid: &str,
        pool: i64,
        now: f64,
        no_fail: bool,
    ) -> Result<crate::logic::game::mining::DigResult, String> {
        self.state.dig(uid, pool, now, no_fail, &mut self.rng)
    }

    fn sync(&mut self) {
        let users: Vec<(String, Json)> = self
            .state
            .users
            .iter()
            .map(|(uid, user)| {
                (
                    uid.clone(),
                    Json::Obj(vec![
                        ("last".to_string(), iso_or_null(user.last)),
                        ("session_left".to_string(), Json::Int(user.session_left)),
                        ("direct".to_string(), Json::Bool(user.direct)),
                        ("last_dig".to_string(), iso_or_null(user.last_dig)),
                        ("session_debt".to_string(), Json::Num(user.session_debt)),
                        ("ready_at".to_string(), iso_or_null(user.ready_at)),
                    ]),
                )
            })
            .collect();
        let root = Json::Obj(vec![("users".to_string(), Json::Obj(users))]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }
}

/// 採掘を1回分実行する（Python 版 execute_mining）。結果文を返す。
pub fn execute_mining(data: &Data, user_id: u64) -> String {
    let uid = user_id.to_string();
    let now = now_epoch();
    let now_i = now_secs();

    // 逮捕ブロック（プリズンマイナー所持時のみ例外）。
    let blocked = prison_block(data, user_id);
    let mut prison_miner_pending = false;
    if let Some(message) = &blocked {
        let has_miner = {
            let mut items = data.items.lock().unwrap();
            items.count(&uid, PRISON_MINER_ITEM, now_i) > 0
        };
        if has_miner {
            prison_miner_pending = true;
        } else {
            return circulation_action_failed(message);
        }
    }
    let no_fail = {
        let mut items = data.items.lock().unwrap();
        items.has_effect(&uid, MINING_NO_FAIL_EFFECT, now_i)
    };

    // セッション開始（無ければ開始する）。
    let mut session_note = String::new();
    {
        let mut mining = data.mining.lock().unwrap();
        let status = mining.state.status(&uid, now);
        if status.session_left <= 0 {
            let direct = {
                let mut items = data.items.lock().unwrap();
                items.has_effect(&uid, DIRECT_DIG_EFFECT, now_i)
                    && items.consume_effect(&uid, DIRECT_DIG_EFFECT, now_i)
            };
            match mining.start_session_with_rng(&uid, now, direct) {
                Ok(granted) => {
                    session_note = format!("（このセッションは {granted} 回まで掘れます）");
                }
                Err(error) => {
                    mining.sync();
                    return circulation_action_failed(&error);
                }
            }
        }
        mining.sync();
    }

    if data.gambling.lock().unwrap().pool_balance() <= 0 {
        return circulation_action_failed(
            "プールにコインがありません…（経済の損失が還流されると掘れるようになります）",
        );
    }
    if prison_miner_pending {
        let mut items = data.items.lock().unwrap();
        if items.remove(&uid, PRISON_MINER_ITEM, 1, now_i).is_err() {
            return circulation_action_failed(
                blocked.as_deref().unwrap_or("逮捕中は採掘できません。"),
            );
        }
    }

    // 1掘り実行。
    let dig = {
        let mut mining = data.mining.lock().unwrap();
        let pool = data.gambling.lock().unwrap().pool_balance();
        let result = mining.dig_with_rng(&uid, pool, now, no_fail);
        mining.sync();
        match result {
            Ok(result) => result,
            Err(error) => return circulation_action_failed(&error),
        }
    };
    let paid = data.gambling.lock().unwrap().pool_pay(dig.roll.coins);
    let mut total = paid;

    // 採掘ドリンク（ブースト効果）の追加抽選。
    let boosted = {
        let mut items = data.items.lock().unwrap();
        items.has_effect(&uid, MINING_BOOST_EFFECT, now_i)
    };
    let mut bonus_paid = 0;
    let mut bonus_hit = false;
    if boosted {
        let roll = {
            let mut mining = data.mining.lock().unwrap();
            let pool = data.gambling.lock().unwrap().pool_balance();
            MiningState::roll_bonus(pool, no_fail, &mut mining.rng)
        };
        bonus_paid = data.gambling.lock().unwrap().pool_pay(roll.coins);
        bonus_hit = true;
        total += bonus_paid;
    }

    // 編成ボーナス（ガチャ編成のレアリティ点合計に応じた確率で追加抽選）。
    let mut party_paid = 0;
    let mut party_hit = false;
    let power = gacha::party_power(data, user_id);
    if power > 0 {
        let roll = {
            let mut mining = data.mining.lock().unwrap();
            let hit = mining.rng.gen::<f64>() < power as f64 * PARTY_BONUS_RATE_PER_POINT;
            if hit {
                let pool = data.gambling.lock().unwrap().pool_balance();
                Some(MiningState::roll_bonus(pool, no_fail, &mut mining.rng))
            } else {
                None
            }
        };
        if let Some(roll) = roll {
            party_paid = data.gambling.lock().unwrap().pool_pay(roll.coins);
            party_hit = true;
            total += party_paid;
        }
    }

    if total > 0 {
        match data
            .wallet
            .change_balance_with(user_id, total, false, Some(NEW_USER_BALANCE))
        {
            ChangeOutcome::Updated(_) => {}
            _ => {
                let mut gambling = data.gambling.lock().unwrap();
                gambling.pool_refund(paid);
                gambling.pool_refund(bonus_paid);
                gambling.pool_refund(party_paid);
                drop(gambling);
                let mut mining = data.mining.lock().unwrap();
                mining.state.rollback_dig(&uid, &dig);
                mining.sync();
                return circulation_action_failed(
                    "コインの反映に失敗しました。時間をおいて再試行してください。",
                );
            }
        }
    }

    let mut lines: Vec<String> = Vec::new();
    if total > 0 {
        lines.push(format!(
            "⛏️ **{} AGO を採掘しました！**",
            fmt_thousands(total)
        ));
        if dig.roll.direct {
            lines.push("🕳️ 直下掘りで一気に掘った！".to_string());
        }
        if dig.roll.jackpot {
            lines.push(format!(
                "🎉 **大量採掘ボーナス！** +{} AGO",
                fmt_thousands(dig.roll.extra)
            ));
        }
        if bonus_hit && bonus_paid > 0 {
            lines.push(format!(
                "🥤 採掘ドリンクで追加の一掘り: +{} AGO",
                fmt_thousands(bonus_paid)
            ));
        }
        if party_hit {
            lines.push(format!(
                "⭐ 編成ボーナスで追加でもう1回掘れた！ +{} AGO",
                fmt_thousands(party_paid)
            ));
        }
    } else if dig.roll.failed {
        lines.push("💨 **採掘失敗…**".to_string());
    } else {
        lines.push("💨 採掘しましたが、プールから払える分がありませんでした。".to_string());
    }
    let pool = data.gambling.lock().unwrap().pool_balance();
    lines.push(format!("残りプール: {} AGO", fmt_thousands(pool)));
    if dig.session_left > 0 {
        lines.push(format!(
            "このセッションはあと {} 回掘れます。",
            dig.session_left
        ));
    } else {
        lines.push("このセッションは終了しました。".to_string());
    }
    if !session_note.is_empty() {
        lines.push(session_note);
    }
    clan::award_points(data, &uid, POINTS_MINING, "mining");
    lines.join("\n")
}

/// 採掘パネルの Embed（Python 版 _mining_embed）。
pub fn mining_embed(data: &Data, user_id: u64, result: Option<&str>) -> CreateEmbed {
    let uid = user_id.to_string();
    let now = now_epoch();
    let (status, pool) = {
        let mut mining = data.mining.lock().unwrap();
        let status = mining.state.status(&uid, now);
        let pool = data.gambling.lock().unwrap().pool_balance();
        (status, pool)
    };
    let mut embed = CreateEmbed::new().title("採掘").colour(MINING_COLOR);
    if let Some(result) = result {
        embed = embed.field("結果", result, false);
    }
    let state = if status.session_left > 0 {
        format!(
            "**掘れます**（このセッションはあと {} 回）",
            status.session_left
        )
    } else if status.cooldown_remaining > 0.0 {
        format!(
            "次に掘れるまで {}",
            format_remaining(status.cooldown_remaining)
        )
    } else {
        "**いま掘れます**".to_string()
    };
    embed = embed.field("状態", state, false);
    embed = embed.field(
        "採掘プール",
        format!("**{} AGO**", fmt_thousands(pool)),
        true,
    );
    embed
}

pub fn mining_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "mining:dig",
    )
    .label("採掘する")
    .style(ButtonStyle::Success)])]
}

/// 採掘パネルを進行する（Python 版 MiningView）。
pub async fn drive_mining_panel(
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
            // タイムアウト時は CV2 のままボタンを無効化する。
            let _ = crate::shared::cv2::edit_message(
                &http.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(
                    &mining_embed(data, owner, None),
                    &mining_components(),
                ),
            )
            .await;
            return Ok(());
        };
        if interaction.data.custom_id != "mining:dig" {
            continue;
        }
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let result = execute_mining(data, owner);
        let _ = crate::shared::cv2::edit_message(
            &http.http,
            message.channel_id,
            message.id,
            &crate::shared::cv2::panel_edit_data(
                &mining_embed(data, owner, Some(&result)),
                &mining_components(),
            ),
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_state_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-mining-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = MiningFeature::load_from(path.clone(), StdRng::seed_from_u64(7));
        {
            let user = feature.state.users.entry("42".to_string()).or_default();
            user.last = Some(1_700_000_000.0);
            user.session_left = 3;
            user.direct = true;
            user.session_debt = 2.5;
        }
        feature.sync();
        let reloaded = MiningFeature::load_from(path.clone(), StdRng::seed_from_u64(7));
        let user = &reloaded.state.users["42"];
        assert_eq!(user.last, Some(1_700_000_000.0));
        assert_eq!(user.session_left, 3);
        assert!(user.direct);
        assert_eq!(user.session_debt, 2.5);
        let _ = std::fs::remove_file(&path);
    }
}
