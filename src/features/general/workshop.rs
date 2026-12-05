//! 工房の Discord 配線（加工機・生産受け取り・合成・委託加工＋パネル）。
//! 元: core/general/workshop/workshop.py（WorkshopStore）
//!     core/general/workshop/craft.py（合成レシピ）
//!     core/general/workshop/cog.py（WorkshopCog / WorkshopView / CraftView）
//!
//! 呼び出し形態は Python 版に合わせる:
//! - 保存は data/workshop.json（環境変数 WORKSHOP_DATA_PATH で変更可）に
//!   Python 版と同じ形式 {"users": {uid: {"machines": [...],
//!   "commissions": [...], "streak": {"days", "last"}}}} で持つ。
//!   anchor / ready_at は JST オフセット付き ISO 文字列、
//!   streak.last は "YYYY-MM-DD"。
//! - パネルは /general の general:workshop / general:craft の代替として
//!   /workshop / /craft で開く。
//! - アイテムの実増減は items の配線ストアを共有する（Python 版が
//!   ItemsCog の ItemStore を共有するのと同じ）。
//! - コインの実移動は Data の LocalWallet 経由。
//!
//! TODO(他配線への依存):
//! - transaction_history への記録は DB 配線時に追加する。
//! - 合成時のクラン貢献（clan.award_points）は接続済み。
//! - パネル画像（workshop_panel_png / craft_panel_png）はテキスト
//!   Embed で代替する。
//!
//! Python 版との差分:
//! - 保存のフラッシュは DirtyFlush（20件/60秒）でなく変更のたびに行う。
//! - anchor が解釈できない加工機は読み込み時に落とす（Python 版は
//!   生産0のまま残る）。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedFooter,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use super::econ::{
    date_string_from_day, day_from_date_string, epoch_from_iso, followup_text, iso_from_epoch,
    jst_day_number, now_secs, wait_owner_action,
};
use super::items::{item_name, ItemsFeature};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::game::hub::prison::format_remaining;
use crate::logic::general::items::{
    item_def, CRAFT_CATALYST_EFFECT, CRAFT_CATALYST_MULTIPLIER, WORKSHOP_HASTE_EFFECT,
    WORKSHOP_HASTE_MULTIPLIER,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::general::workshop::craft::{
    combine_rare_boost, craftable_item_ids, find_recipe, is_rare_outcome, recipe_key, roll_outcome,
};
use crate::logic::general::workshop::{
    commission_slots, lifetime_days, machine_tier, pending_cycles, roll_production,
    streak_bonus_rate, streak_days_after_claim, streak_days_alive, streak_status, COMMISSION_HOURS,
    COMMISSION_RARE_BOOST, MACHINE_TIERS,
};
use crate::logic::support::common::Json;
use crate::logic::support::emojis::SUCCESS;
use crate::logic::support::messages::{
    craft_action_failed, workshop_action_failed, COIN_UPDATE_FAILED_RETRY, REFUND_FAILED_CONTACT,
};
use crate::shared::economy_image::{render_panel_png, PanelRow, PanelSection};
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// パネルの色（Python 版 WORKSHOP_COLOR）。
pub const WORKSHOP_COLOR: u32 = 0x95A5A6;
/// 合成パネルのフッター（Python 版 _CRAFT_FOOTER）。
pub const CRAFT_FOOTER: &str = "組み合わせは試して見つけてください。";
/// 加工機購入時の履歴送信先 ID（Python 版 WORKSHOP_ID）。
pub const WORKSHOP_ID: &str = "WORKSHOP";
/// パネルのタイムアウト（Python 版 WorkshopView の timeout=180）。
const PANEL_TIMEOUT: Duration = Duration::from_secs(180);

/// workshop.json の保存先（Python 版 WORKSHOP_DATA_PATH 優先）。
pub fn workshop_path() -> PathBuf {
    match std::env::var_os("WORKSHOP_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => crate::features::game::data_file("workshop.json"),
    }
}

/// 加工機1台（Python 版 {"tier", "anchor", "cycles_left"}）。
#[derive(Debug, Clone, PartialEq)]
struct Machine {
    tier: String,
    /// 生産アンカー（Unix 秒）。
    anchor: i64,
    cycles_left: i64,
}

/// 委託加工1件（Python 版 {"a", "b", "ready_at"}）。
#[derive(Debug, Clone, PartialEq)]
struct Commission {
    a: String,
    b: String,
    /// 完了時刻（Unix 秒）。
    ready_at: i64,
}

/// ユーザー1人分の工房状態。
#[derive(Debug, Clone, Default, PartialEq)]
struct WorkshopUser {
    machines: Vec<Machine>,
    commissions: Vec<Commission>,
    streak_days: i64,
    /// 最終 claim 日（JST の日番号）。
    streak_last_day: Option<i64>,
}

/// 生産受け取りの結果（Python 版 claim_production の戻り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimOutcome {
    pub items: BTreeMap<String, i64>,
    pub cycles: i64,
    pub streak_days: i64,
    pub bonus_rate: f64,
    pub exhausted: Vec<String>,
}

/// 委託受け取り1件の結果（Python 版 claim_commissions の要素）。
#[derive(Debug, Clone, PartialEq)]
pub struct CommissionOutcome {
    /// レシピキー順の入力ペア。
    pub inputs: (String, String),
    pub item: String,
    pub count: i64,
    pub rare: bool,
}

/// 工房の配線側ストア（Python 版 WorkshopStore）。
pub struct WorkshopFeature {
    file: JsonStore,
    users: BTreeMap<String, WorkshopUser>,
    rng: StdRng,
}

impl WorkshopFeature {
    /// 既定の保存先で開く。
    pub fn load_default() -> Self {
        Self::load_from(workshop_path(), StdRng::from_entropy())
    }

    /// 保存先を指定して開く（テスト用に rng も差し替えられる）。
    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let users = clean_state(file.state());
        Self { file, users, rng }
    }

    /// 状態を Python 版と同じ JSON 形式で保存する。
    fn sync(&mut self) {
        let mut user_pairs: Vec<(String, Json)> = Vec::new();
        for (uid, user) in &self.users {
            let machines = Json::Arr(
                user.machines
                    .iter()
                    .map(|machine| {
                        Json::Obj(vec![
                            ("tier".to_string(), Json::Str(machine.tier.clone())),
                            (
                                "anchor".to_string(),
                                Json::Str(iso_from_epoch(machine.anchor as f64)),
                            ),
                            ("cycles_left".to_string(), Json::Int(machine.cycles_left)),
                        ])
                    })
                    .collect(),
            );
            let commissions = Json::Arr(
                user.commissions
                    .iter()
                    .map(|job| {
                        Json::Obj(vec![
                            ("a".to_string(), Json::Str(job.a.clone())),
                            ("b".to_string(), Json::Str(job.b.clone())),
                            (
                                "ready_at".to_string(),
                                Json::Str(iso_from_epoch(job.ready_at as f64)),
                            ),
                        ])
                    })
                    .collect(),
            );
            let streak = Json::Obj(vec![
                ("days".to_string(), Json::Int(user.streak_days)),
                (
                    "last".to_string(),
                    match user.streak_last_day {
                        Some(day) => Json::Str(date_string_from_day(day)),
                        None => Json::Null,
                    },
                ),
            ]);
            user_pairs.push((
                uid.clone(),
                Json::Obj(vec![
                    ("machines".to_string(), machines),
                    ("commissions".to_string(), commissions),
                    ("streak".to_string(), streak),
                ]),
            ));
        }
        let root = Json::Obj(vec![("users".to_string(), Json::Obj(user_pairs))]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    fn user(&mut self, user_id: &str) -> &mut WorkshopUser {
        self.users.entry(user_id.to_string()).or_default()
    }

    /// 所有加工機の一覧。
    pub fn machines(&mut self, user_id: &str) -> Vec<(String, i64, i64)> {
        self.user(user_id)
            .machines
            .iter()
            .map(|m| (m.tier.clone(), m.anchor, m.cycles_left))
            .collect()
    }

    /// 委託加工の一覧。
    pub fn commissions(&mut self, user_id: &str) -> Vec<(String, String, i64)> {
        self.user(user_id)
            .commissions
            .iter()
            .map(|job| (job.a.clone(), job.b.clone(), job.ready_at))
            .collect()
    }

    /// 委託加工の並行上限（所有する最上位ティアで決まる。未所有は0）。
    pub fn commission_slots(&mut self, user_id: &str) -> i64 {
        let tiers: Vec<&str> = self
            .user(user_id)
            .machines
            .iter()
            .map(|m| m.tier.as_str())
            .collect();
        commission_slots(&tiers)
    }

    /// 溜まっている完成サイクル数の合計（状態は変えない）。
    pub fn total_pending(&mut self, user_id: &str, now: i64, time_scale: f64) -> i64 {
        self.user(user_id)
            .machines
            .iter()
            .filter_map(|machine| {
                machine_tier(&machine.tier).map(|tier| {
                    pending_cycles(tier, machine.anchor, machine.cycles_left, now, time_scale)
                })
            })
            .sum()
    }

    /// 表示用ストリーク（現在の日数, いま claim した場合のボーナス率）。
    pub fn streak_status(&mut self, user_id: &str, today: i64) -> (i64, f64) {
        let user = self.user(user_id);
        streak_status(user.streak_days, user.streak_last_day, today)
    }

    /// 生きているストリーク日数。
    pub fn streak_days_alive(&mut self, user_id: &str, today: i64) -> i64 {
        let user = self.user(user_id);
        streak_days_alive(user.streak_days, user.streak_last_day, today)
    }

    /// 加工機を1台追加する（生産アンカーは購入時刻）。
    pub fn add_machine(&mut self, user_id: &str, tier_id: &str, now: i64) -> Result<(), String> {
        let tier = machine_tier(tier_id).ok_or_else(|| "その加工機は存在しません。".to_string())?;
        self.user(user_id).machines.push(Machine {
            tier: tier_id.to_string(),
            anchor: now,
            cycles_left: tier.lifespan_cycles,
        });
        self.sync();
        Ok(())
    }

    /// 溜まった生産分を確定する（所持への追加は呼び出し側）。
    pub fn claim_production(&mut self, user_id: &str, now: i64, time_scale: f64) -> ClaimOutcome {
        let scale = if time_scale > 0.0 { time_scale } else { 1.0 };
        let today = jst_day_number(now as f64);
        // self.rng と同時に使うため、ユーザー状態は値で取り出してから処理する。
        let (streak_days0, streak_last0) = {
            let user = self.user(user_id);
            (user.streak_days, user.streak_last_day)
        };
        let plan: Vec<(usize, i64)> = {
            let user = self.user(user_id);
            user.machines
                .iter()
                .enumerate()
                .map(|(index, machine)| {
                    let cycles = machine_tier(&machine.tier)
                        .map(|tier| {
                            pending_cycles(tier, machine.anchor, machine.cycles_left, now, scale)
                        })
                        .unwrap_or(0);
                    (index, cycles)
                })
                .collect()
        };
        let total_cycles: i64 = plan.iter().map(|(_, cycles)| cycles).sum();
        if total_cycles <= 0 {
            return ClaimOutcome {
                items: BTreeMap::new(),
                cycles: 0,
                streak_days: streak_days_alive(streak_days0, streak_last0, today),
                bonus_rate: 0.0,
                exhausted: Vec::new(),
            };
        }
        let streak_days = streak_days_after_claim(streak_days0, streak_last0, today);
        let bonus_rate = streak_bonus_rate(streak_days);
        let mut items: BTreeMap<String, i64> = BTreeMap::new();
        let mut exhausted: Vec<String> = Vec::new();
        let mut survivors: Vec<Machine> = Vec::new();
        let machines = {
            let user = self.user(user_id);
            std::mem::take(&mut user.machines)
        };
        for (machine, (_, cycles)) in machines.into_iter().zip(plan.iter()) {
            let cycles = *cycles;
            if cycles <= 0 {
                survivors.push(machine);
                continue;
            }
            let Some(tier) = machine_tier(&machine.tier) else {
                survivors.push(machine);
                continue;
            };
            for _ in 0..cycles {
                let produced = roll_production(tier, &mut self.rng);
                *items.entry(produced.to_string()).or_insert(0) += 1;
                if bonus_rate > 0.0 && rand::Rng::gen::<f64>(&mut self.rng) < bonus_rate {
                    let bonus = roll_production(tier, &mut self.rng);
                    *items.entry(bonus.to_string()).or_insert(0) += 1;
                }
            }
            let mut machine = machine;
            machine.cycles_left -= cycles;
            if machine.cycles_left <= 0 {
                exhausted.push(machine.tier.clone());
                continue;
            }
            // アンカーは余り時間だけ残して進める（余りは倍率換算の時間
            // なので実時間へ割り戻す）。
            let cycle_seconds = tier.cycle_hours * 3600;
            let elapsed = (now - machine.anchor).max(0) as f64;
            let accrued = (elapsed * scale).min((tier.storage_hours * 3600) as f64);
            let remainder = accrued - cycles as f64 * cycle_seconds as f64;
            machine.anchor = now - (remainder.max(0.0) / scale) as i64;
            survivors.push(machine);
        }
        {
            let user = self.user(user_id);
            user.machines = survivors;
            user.streak_days = streak_days;
            user.streak_last_day = Some(today);
        }
        self.sync();
        ClaimOutcome {
            items,
            cycles: total_cycles,
            streak_days,
            bonus_rate,
            exhausted,
        }
    }

    /// 素材2個を預けて委託加工を開始する（素材はこの時点で消費される）。
    pub fn start_commission(
        &mut self,
        items: &mut ItemsFeature,
        user_id: &str,
        item_a: &str,
        item_b: &str,
        now: i64,
    ) -> Result<(), String> {
        if item_def(item_a).is_none() || item_def(item_b).is_none() {
            return Err("そのアイテムは存在しません。".to_string());
        }
        if find_recipe(item_a, item_b).is_none() {
            return Err("その組み合わせでは何も作れません。".to_string());
        }
        let slots = self.commission_slots(user_id);
        if slots <= 0 {
            return Err("委託加工には加工機が必要です。".to_string());
        }
        if self.user(user_id).commissions.len() as i64 >= slots {
            return Err(format!("委託加工は同時に{slots}件までです。"));
        }
        consume_inputs(items, user_id, item_a, item_b, now)?;
        self.user(user_id).commissions.push(Commission {
            a: item_a.to_string(),
            b: item_b.to_string(),
            ready_at: now + (COMMISSION_HOURS * 3600.0) as i64,
        });
        self.sync();
        Ok(())
    }

    /// 完了した委託を引き取り、結果を所持に加える。未完了分は残す。
    pub fn claim_commissions(
        &mut self,
        items: &mut ItemsFeature,
        user_id: &str,
        now: i64,
        extra_rare_boost: f64,
    ) -> Vec<CommissionOutcome> {
        let mut results = Vec::new();
        let jobs = {
            let user = self.user(user_id);
            std::mem::take(&mut user.commissions)
        };
        let original_len = jobs.len();
        let mut remaining = Vec::new();
        for job in jobs {
            if job.ready_at > now {
                remaining.push(job);
                continue;
            }
            let Some(recipe) = find_recipe(&job.a, &job.b) else {
                continue;
            };
            let boost = combine_rare_boost(&[COMMISSION_RARE_BOOST, extra_rare_boost]);
            let (item_id, count) = roll_outcome(recipe, &mut self.rng, boost);
            let _ = items.add(user_id, item_id, count, None, now);
            let (a, b) = recipe_key(&job.a, &job.b);
            results.push(CommissionOutcome {
                inputs: (a.to_string(), b.to_string()),
                item: item_id.to_string(),
                count,
                rare: is_rare_outcome(recipe, item_id),
            });
        }
        let changed = remaining.len() != original_len;
        {
            let user = self.user(user_id);
            user.commissions = remaining;
        }
        if changed {
            self.sync();
        }
        results
    }
}

/// 合成素材2個を消費する（Python 版 craft.consume_inputs）。
/// 不足したら ItemError 相当の文言で何も変えない。
pub fn consume_inputs(
    items: &mut ItemsFeature,
    user_id: &str,
    item_a: &str,
    item_b: &str,
    now: i64,
) -> Result<(), String> {
    if item_a == item_b {
        let name = item_name(item_a);
        if items.count(user_id, item_a, now) < 2 {
            return Err(format!("{name}が2個必要です。"));
        }
        items.remove(user_id, item_a, 2, now)?;
        return Ok(());
    }
    for item_id in [item_a, item_b] {
        if items.count(user_id, item_id, now) < 1 {
            return Err(format!("{}が不足しています。", item_name(item_id)));
        }
    }
    items.remove(user_id, item_a, 1, now)?;
    if let Err(error) = items.remove(user_id, item_b, 1, now) {
        let _ = items.add(user_id, item_a, 1, None, now);
        return Err(error);
    }
    Ok(())
}

fn json_str(value: Option<&Json>) -> Option<&str> {
    match value {
        Some(Json::Str(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// Python 版 _clean_state: 保存 JSON を内部状態へ寄せる。
fn clean_state(raw: &Json) -> BTreeMap<String, WorkshopUser> {
    let mut users: BTreeMap<String, WorkshopUser> = BTreeMap::new();
    let Some(Json::Obj(user_map)) = raw.get("users") else {
        return users;
    };
    for (uid, entry) in user_map {
        let Json::Obj(_) = entry else {
            continue;
        };
        let mut user = WorkshopUser::default();
        if let Some(Json::Arr(machines)) = entry.get("machines") {
            for machine in machines {
                let (Some(tier_id), Some(anchor_text)) = (
                    json_str(machine.get("tier")),
                    json_str(machine.get("anchor")),
                ) else {
                    continue;
                };
                let Some(tier) = machine_tier(tier_id) else {
                    continue;
                };
                let Some(anchor) = epoch_from_iso(anchor_text) else {
                    continue;
                };
                // Python 版: int（bool は除く）のときだけ値を採用し、
                // それ以外は満タンの耐久で移行する。
                let cycles_left = match machine.get("cycles_left") {
                    Some(Json::Int(value)) => (*value).clamp(0, tier.lifespan_cycles),
                    _ => tier.lifespan_cycles,
                };
                if cycles_left > 0 {
                    user.machines.push(Machine {
                        tier: tier_id.to_string(),
                        anchor: anchor as i64,
                        cycles_left,
                    });
                }
            }
        }
        if let Some(Json::Arr(jobs)) = entry.get("commissions") {
            for job in jobs {
                let (Some(a), Some(b), Some(ready_text)) = (
                    json_str(job.get("a")),
                    json_str(job.get("b")),
                    json_str(job.get("ready_at")),
                ) else {
                    continue;
                };
                if item_def(a).is_none() || item_def(b).is_none() || find_recipe(a, b).is_none() {
                    continue;
                }
                user.commissions.push(Commission {
                    a: a.to_string(),
                    b: b.to_string(),
                    ready_at: epoch_from_iso(ready_text)
                        .map(|e| e as i64)
                        .unwrap_or(i64::MIN),
                });
            }
        }
        if let Some(streak) = entry.get("streak") {
            let days = match streak.get("days") {
                Some(Json::Int(value)) => *value,
                _ => 0,
            };
            let last = json_str(streak.get("last")).and_then(day_from_date_string);
            if days > 0 {
                if let Some(last) = last {
                    user.streak_days = days;
                    user.streak_last_day = Some(last);
                }
            }
        }
        if !user.machines.is_empty() || !user.commissions.is_empty() || user.streak_days > 0 {
            users.insert(uid.clone(), user);
        }
    }
    users
}

// ---------------------------------------------------------------------------
// 実行部（Python 版 WorkshopCog.execute_*）
// ---------------------------------------------------------------------------

/// 加工機を買う（Python 版 execute_buy_machine）。
pub fn execute_buy_machine(data: &Data, user_id: u64, tier_id: &str) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return workshop_action_failed(&blocked);
    }
    let Some(tier) = machine_tier(tier_id) else {
        return workshop_action_failed("その加工機は存在しません。");
    };
    let balance = match data.wallet.change_balance(user_id, -tier.price, true) {
        ChangeOutcome::Insufficient => return workshop_action_failed("コインが不足しています。"),
        ChangeOutcome::Failed => return workshop_action_failed(COIN_UPDATE_FAILED_RETRY),
        ChangeOutcome::Updated(balance) => balance,
    };
    let added = {
        let mut workshop = data.workshop.lock().unwrap();
        workshop.add_machine(&user_id.to_string(), tier_id, now_secs())
    };
    if let Err(error) = added {
        return match data.wallet.change_balance(user_id, tier.price, false) {
            ChangeOutcome::Updated(_) => workshop_action_failed(&error),
            _ => workshop_action_failed(&format!("{error}\n{REFUND_FAILED_CONTACT}")),
        };
    }
    format!(
        "{SUCCESS} **{}を購入しました**\n{} AGO（{}時間ごとに素材を生産します）\n\
         寿命は{}サイクル分（満稼働で約{:.0}日）の使い捨てです\nコイン残高: {} AGO",
        tier.name,
        fmt_thousands(tier.price),
        tier.cycle_hours,
        tier.lifespan_cycles,
        lifetime_days(tier_id).unwrap_or(0.0),
        fmt_thousands(balance)
    )
}

/// 生産物を受け取る（Python 版 execute_claim）。
pub fn execute_claim(data: &Data, user_id: u64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return workshop_action_failed(&blocked);
    }
    let uid = user_id.to_string();
    let now = now_secs();
    let time_scale = {
        let mut items = data.items.lock().unwrap();
        if items.has_effect(&uid, WORKSHOP_HASTE_EFFECT, now) {
            WORKSHOP_HASTE_MULTIPLIER
        } else {
            1.0
        }
    };
    let outcome = {
        let mut workshop = data.workshop.lock().unwrap();
        workshop.claim_production(&uid, now, time_scale)
    };
    if outcome.cycles <= 0 {
        return workshop_action_failed("まだ受け取れる生産物がありません。");
    }
    {
        let mut items = data.items.lock().unwrap();
        for (item_id, count) in &outcome.items {
            let _ = items.add(&uid, item_id, *count, None, now);
        }
    }
    let mut lines = vec![format!(
        "{SUCCESS} **生産物を {} サイクル分受け取りました**",
        outcome.cycles
    )];
    for (item_id, count) in &outcome.items {
        lines.push(format!("・{} ×{}", item_name(item_id), count));
    }
    for tier_id in &outcome.exhausted {
        if let Some(tier) = machine_tier(tier_id) {
            lines.push(format!(
                "・{} は寿命が尽きて使えなくなりました（使い捨て）",
                tier.name
            ));
        }
    }
    if outcome.bonus_rate > 0.0 {
        lines.push(format!(
            "連続稼働ストリーク {} 日（生産ボーナスが付きました）",
            outcome.streak_days
        ));
    }
    lines.join("\n")
}

/// 合成触媒の倍率（発動中だけ CRAFT_CATALYST_MULTIPLIER）。
fn catalyst_boost(data: &Data, user_id: u64, now: i64) -> f64 {
    let mut items = data.items.lock().unwrap();
    if items.has_effect(&user_id.to_string(), CRAFT_CATALYST_EFFECT, now) {
        CRAFT_CATALYST_MULTIPLIER
    } else {
        1.0
    }
}

/// 即時合成（Python 版 execute_craft）。
pub fn execute_craft(data: &Data, user_id: u64, item_a: &str, item_b: &str) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return craft_action_failed(&blocked);
    }
    let uid = user_id.to_string();
    let now = now_secs();
    if item_def(item_a).is_none() || item_def(item_b).is_none() {
        return craft_action_failed("そのアイテムは存在しません。");
    }
    let Some(recipe) = find_recipe(item_a, item_b) else {
        return craft_action_failed("その組み合わせでは何も作れません。");
    };
    let rare_boost = catalyst_boost(data, user_id, now);
    let (item_id, count) = {
        let mut items = data.items.lock().unwrap();
        if let Err(error) = consume_inputs(&mut items, &uid, item_a, item_b, now) {
            return craft_action_failed(&error);
        }
        let mut rng = rand::thread_rng();
        let rolled = roll_outcome(recipe, &mut rng, rare_boost);
        let _ = items.add(&uid, rolled.0, rolled.1, None, now);
        rolled
    };
    // クラン貢献フック（所属中のみ・失敗しても合成に影響させない）。
    crate::features::game::clan::award_points(
        data,
        &uid,
        crate::logic::game::clan::POINTS_CRAFT,
        "craft",
    );
    let names = format!("{} ＋ {}", item_name(item_a), item_name(item_b));
    let outcome = format!("{} ×{}", item_name(item_id), count);
    if is_rare_outcome(recipe, item_id) {
        format!("✨ **大成功！** {names} → **{outcome}**")
    } else {
        format!("{SUCCESS} **合成しました** {names} → **{outcome}**")
    }
}

/// 委託加工を開始する（Python 版 execute_commission）。
pub fn execute_commission(data: &Data, user_id: u64, item_a: &str, item_b: &str) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return craft_action_failed(&blocked);
    }
    let uid = user_id.to_string();
    let now = now_secs();
    let started = {
        let mut workshop = data.workshop.lock().unwrap();
        let mut items = data.items.lock().unwrap();
        workshop.start_commission(&mut items, &uid, item_a, item_b, now)
    };
    match started {
        Ok(()) => format!(
            "{SUCCESS} **委託加工を開始しました** {} ＋ {}\n\
             約{:.0}時間後に工房から受け取れます。通常の合成よりレアな結果が出やすくなります。",
            item_name(item_a),
            item_name(item_b),
            COMMISSION_HOURS
        ),
        Err(error) => craft_action_failed(&error),
    }
}

/// 委託加工を受け取る（Python 版 execute_claim_commissions）。
pub fn execute_claim_commissions(data: &Data, user_id: u64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return workshop_action_failed(&blocked);
    }
    let uid = user_id.to_string();
    let now = now_secs();
    let has_jobs = {
        let mut workshop = data.workshop.lock().unwrap();
        !workshop.commissions(&uid).is_empty()
    };
    if !has_jobs {
        return workshop_action_failed("委託加工中の品目がありません。");
    }
    let extra_boost = catalyst_boost(data, user_id, now);
    let results = {
        let mut workshop = data.workshop.lock().unwrap();
        let mut items = data.items.lock().unwrap();
        workshop.claim_commissions(&mut items, &uid, now, extra_boost)
    };
    if results.is_empty() {
        return workshop_action_failed("まだ完了した委託加工がありません。");
    }
    let mut lines = vec![format!(
        "{SUCCESS} **委託加工を {} 件受け取りました**",
        results.len()
    )];
    for result in &results {
        let names = format!(
            "{} ＋ {}",
            item_name(&result.inputs.0),
            item_name(&result.inputs.1)
        );
        let outcome = format!("{} ×{}", item_name(&result.item), result.count);
        let mark = if result.rare { "✨ " } else { "" };
        lines.push(format!("・{mark}{names} → **{outcome}**"));
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// パネル（Python 版 WorkshopView / BuyMachineView / CraftView）
// ---------------------------------------------------------------------------

/// 加工機ティアの表示行（Python 版 _tier_lines）。
fn tier_lines() -> Vec<String> {
    MACHINE_TIERS
        .iter()
        .map(|tier| {
            let materials: Vec<String> = tier
                .production
                .iter()
                .map(|(item_id, _)| item_name(item_id))
                .collect();
            format!(
                "・**{}** — {} AGO（{}時間ごとに {} を生産、貯蔵は{}時間分まで、\
                 寿命{}サイクル（満稼働で約{:.0}日）で消える使い捨て）",
                tier.name,
                fmt_thousands(tier.price),
                tier.cycle_hours,
                materials.join("・"),
                tier.storage_hours,
                tier.lifespan_cycles,
                lifetime_days(tier.id).unwrap_or(0.0)
            )
        })
        .collect()
}

/// 工房パネルの画像ファイル名（Python 版 WORKSHOP_FILENAME）。
pub const WORKSHOP_FILENAME: &str = "workshop_panel.png";
/// 工房パネルのアクセント色（Python 版 WORKSHOP_ACCENT）。
pub const WORKSHOP_ACCENT: (u8, u8, u8) = (96, 125, 139);

/// 購入一覧の行（Python 版 _tier_rows）。
fn tier_rows() -> Vec<PanelRow> {
    MACHINE_TIERS
        .iter()
        .map(|tier| {
            let materials: Vec<String> = tier
                .production
                .iter()
                .map(|(item_id, _)| item_name(item_id))
                .collect();
            PanelRow::new(tier.name, format!("{} AGO", fmt_thousands(tier.price))).with_sub(
                format!(
                    "{}時間ごとに {} を生産、貯蔵は{}時間分まで、寿命{}サイクル（満稼働で約{:.0}日）で消える使い捨て",
                    tier.cycle_hours,
                    materials.join("・"),
                    tier.storage_hours,
                    tier.lifespan_cycles,
                    lifetime_days(tier.id).unwrap_or(0.0)
                ),
            )
        })
        .collect()
}

/// 工房パネル PNG（Python 版 workshop_panel_png）。
/// フォントが無ければ None。
pub fn workshop_panel_png(data: &Data, user_id: u64, now: i64) -> Option<Vec<u8>> {
    let font = crate::features::game::board::load_board_font()?;
    let uid = user_id.to_string();
    let today = jst_day_number(now as f64);
    let mut workshop = data.workshop.lock().unwrap();
    let mut machine_rows: Vec<PanelRow> = Vec::new();
    for (tier_id, anchor, cycles_left) in workshop.machines(&uid) {
        let Some(tier) = machine_tier(&tier_id) else {
            continue;
        };
        let pending = pending_cycles(tier, anchor, cycles_left, now, 1.0);
        let max_cycles = tier.storage_hours / tier.cycle_hours;
        let mut state = format!("生産完了 {pending} サイクル分");
        if pending >= max_cycles {
            state.push_str("（貯蔵上限で停止中）");
        }
        if pending >= cycles_left {
            state.push_str("（受け取ると寿命が尽きます）");
        }
        let lifespan = tier.lifespan_cycles.max(1);
        machine_rows.push(
            PanelRow::new(tier.name, format!("残り寿命 {cycles_left} サイクル"))
                .with_sub(state)
                .with_bar((cycles_left as f64 / lifespan as f64).clamp(0.0, 1.0)),
        );
    }
    let (streak_days, _) = workshop.streak_status(&uid, today);
    let banner = if streak_days > 0 {
        format!("連続稼働ストリーク {streak_days} 日（受け取り続けると生産ボーナスが付きます）")
    } else {
        String::new()
    };
    let mut sections = vec![PanelSection::new(
        Some("所有加工機".to_string()),
        machine_rows,
    )];
    let jobs = workshop.commissions(&uid);
    if !jobs.is_empty() {
        let rows: Vec<PanelRow> = jobs
            .iter()
            .map(|(a, b, ready_at)| {
                let names = format!("{} ＋ {}", item_name(a), item_name(b));
                if *ready_at <= now {
                    PanelRow::new(names, "受け取り可能")
                } else {
                    PanelRow::new(
                        names,
                        format!("完了まで{}", format_remaining((*ready_at - now) as f64)),
                    )
                }
            })
            .collect();
        sections.push(PanelSection::new(Some("委託加工".to_string()), rows));
    }
    sections.push(PanelSection::new(
        Some("加工機（購入）".to_string()),
        tier_rows(),
    ));
    Some(render_panel_png(
        &font,
        "工房",
        &sections,
        WORKSHOP_ACCENT,
        "",
        &banner,
        None,
        &std::collections::HashMap::new(),
        "まだ記録がありません。",
        "workshop-panel",
    ))
}

/// 工房パネルの Embed と画像（Python 版 _workshop_embed(image=True)）。
/// 画像が描ければ画像参照だけの Embed と PNG を返し、無ければテキスト版。
pub fn workshop_embed_with_image(
    data: &Data,
    user_id: u64,
    now: i64,
) -> (CreateEmbed, Option<Vec<u8>>) {
    match workshop_panel_png(data, user_id, now) {
        Some(png) => {
            let embed = CreateEmbed::new()
                .title("工房")
                .color(WORKSHOP_COLOR)
                .image(format!("attachment://{WORKSHOP_FILENAME}"));
            (embed, Some(png))
        }
        None => (workshop_embed(data, user_id, now), None),
    }
}

/// 工房パネルの Embed（Python 版 _workshop_embed のテキスト版）。
pub fn workshop_embed(data: &Data, user_id: u64, now: i64) -> CreateEmbed {
    let uid = user_id.to_string();
    let today = jst_day_number(now as f64);
    let mut workshop = data.workshop.lock().unwrap();
    let mut embed = CreateEmbed::new().title("工房").color(WORKSHOP_COLOR);
    let machines = workshop.machines(&uid);
    if machines.is_empty() {
        embed = embed.field("所有加工機", "（なし）", false);
    } else {
        let mut lines = Vec::new();
        for (tier_id, anchor, cycles_left) in &machines {
            let Some(tier) = machine_tier(tier_id) else {
                continue;
            };
            let pending = pending_cycles(tier, *anchor, *cycles_left, now, 1.0);
            let max_cycles = tier.storage_hours / tier.cycle_hours;
            let mut state = format!("生産完了 {pending} サイクル分");
            if pending >= max_cycles {
                state.push_str("（貯蔵上限で停止中）");
            }
            if pending >= *cycles_left {
                state.push_str("（受け取ると寿命が尽きます）");
            }
            lines.push(format!(
                "・{} — {}／残り寿命 {} サイクル",
                tier.name, state, cycles_left
            ));
        }
        embed = embed.field("所有加工機", lines.join("\n"), false);
    }
    let (streak_days, _) = workshop.streak_status(&uid, today);
    if streak_days > 0 {
        embed = embed.field(
            "連続稼働ストリーク",
            format!("{streak_days} 日（受け取り続けると生産ボーナスが付きます）"),
            false,
        );
    }
    let jobs = workshop.commissions(&uid);
    if !jobs.is_empty() {
        let lines: Vec<String> = jobs
            .iter()
            .map(|(a, b, ready_at)| {
                let names = format!("{} ＋ {}", item_name(a), item_name(b));
                if *ready_at <= now {
                    format!("・{names} — 受け取り可能")
                } else {
                    format!(
                        "・{names} — 完了まで{}",
                        format_remaining((*ready_at - now) as f64)
                    )
                }
            })
            .collect();
        embed = embed.field("委託加工", lines.join("\n"), false);
    }
    embed.field("加工機（購入）", tier_lines().join("\n"), false)
}

pub fn workshop_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("workshop:buy")
            .label("加工機を買う")
            .style(ButtonStyle::Success),
        CreateButton::new("workshop:claim")
            .label("生産物を受け取る")
            .style(ButtonStyle::Primary),
        CreateButton::new("workshop:claim_commission")
            .label("委託を受け取る")
            .style(ButtonStyle::Primary),
    ])]
}

fn buy_machine_components() -> Vec<CreateActionRow> {
    let buttons: Vec<CreateButton> = MACHINE_TIERS
        .iter()
        .map(|tier| {
            CreateButton::new(format!("workshop:buy:{}", tier.id))
                .label(format!(
                    "{}（{} AGO）",
                    tier.name,
                    fmt_thousands(tier.price)
                ))
                .style(ButtonStyle::Success)
        })
        .collect();
    vec![CreateActionRow::Buttons(buttons)]
}

/// 加工機購入ビューを新しいメッセージで開いて進行する
/// （Python 版 BuyMachineView）。
pub async fn drive_buy_machine(ctx: &Context<'_>, data: &Data, owner: u64) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let buy_embed = CreateEmbed::new()
        .title("加工機を買う")
        .color(WORKSHOP_COLOR);
    let message = crate::shared::cv2::send_message(
        &http.http,
        channel_id,
        &crate::shared::cv2::panel_data(&buy_embed, &buy_machine_components()),
    )
    .await?;
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            super::econ::disable_panel_v2(http, &message, &buy_embed, &buy_machine_components())
                .await;
            return Ok(());
        };
        let Some(tier_id) = interaction.data.custom_id.strip_prefix("workshop:buy:") else {
            continue;
        };
        let tier_id = tier_id.to_string();
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let result = execute_buy_machine(data, owner, &tier_id);
        followup_text(http, &interaction, &result).await?;
    }
}

/// 工房パネルを進行する（Python 版 WorkshopView）。
pub async fn drive_workshop_panel(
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
            super::econ::disable_panel_v2(
                http,
                &message,
                &workshop_embed(data, owner, now_secs()),
                &workshop_components(),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "workshop:buy" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                drive_buy_machine(ctx, data, owner).await?;
            }
            "workshop:claim" | "workshop:claim_commission" => {
                let is_claim = interaction.data.custom_id == "workshop:claim";
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let result = if is_claim {
                    execute_claim(data, owner)
                } else {
                    execute_claim_commissions(data, owner)
                };
                followup_text(http, &interaction, &result).await?;
            }
            _ => {}
        }
    }
}

/// 合成に使える所持素材（Python 版 craft_panel_rows）。
pub fn craftable_inventory(data: &Data, user_id: u64, now: i64) -> Vec<(String, i64)> {
    let craftable = craftable_item_ids();
    let mut items = data.items.lock().unwrap();
    items
        .inventory(&user_id.to_string(), now)
        .into_iter()
        .filter(|(item_id, count)| craftable.contains(&item_id.as_str()) && *count > 0)
        .collect()
}

/// 合成パネルの画像ファイル名（Python 版 CRAFT_FILENAME 相当）。
pub const CRAFT_FILENAME: &str = "craft_panel.png";

/// 合成パネル PNG（Python 版 craft_panel_png）。
/// フォントが無ければ None。
pub fn craft_panel_png(data: &Data, user_id: u64, now: i64) -> Option<Vec<u8>> {
    let font = crate::features::game::board::load_board_font()?;
    let rows: Vec<PanelRow> = craftable_inventory(data, user_id, now)
        .iter()
        .map(|(item_id, count)| PanelRow::new(item_name(item_id), format!("×{count}")))
        .collect();
    Some(render_panel_png(
        &font,
        "合成",
        &[PanelSection::new(
            Some("合成に使える所持素材".to_string()),
            rows,
        )],
        WORKSHOP_ACCENT,
        "",
        "",
        None,
        &std::collections::HashMap::new(),
        "まだ記録がありません。",
        "craft-panel",
    ))
}

/// 合成パネルの Embed と画像。画像が描ければ画像参照つき Embed と
/// PNG を返し、無ければテキスト版。
pub fn craft_embed_with_image(
    data: &Data,
    user_id: u64,
    now: i64,
    commission: bool,
) -> (CreateEmbed, Option<Vec<u8>>) {
    match craft_panel_png(data, user_id, now) {
        Some(png) => {
            let mut embed = CreateEmbed::new()
                .title("合成")
                .color(WORKSHOP_COLOR)
                .footer(CreateEmbedFooter::new(CRAFT_FOOTER))
                .image(format!("attachment://{CRAFT_FILENAME}"));
            if commission {
                embed = embed.description(
                    "委託加工: 素材を2つ選んで「委託する」を押してください。\
                     時間をかけて、通常の合成よりレアな結果が出やすくなります。",
                );
            }
            (embed, Some(png))
        }
        None => (craft_embed(data, user_id, now, commission), None),
    }
}

/// 合成パネルの Embed（Python 版 _craft_embed のテキスト版）。
pub fn craft_embed(data: &Data, user_id: u64, now: i64, commission: bool) -> CreateEmbed {
    let owned = craftable_inventory(data, user_id, now);
    let mut embed = CreateEmbed::new()
        .title("合成")
        .color(WORKSHOP_COLOR)
        .footer(CreateEmbedFooter::new(CRAFT_FOOTER));
    if commission {
        embed = embed.description(
            "委託加工: 素材を2つ選んで「委託する」を押してください。\
             時間をかけて、通常の合成よりレアな結果が出やすくなります。",
        );
    }
    let value = if owned.is_empty() {
        "（なし）".to_string()
    } else {
        owned
            .iter()
            .map(|(item_id, count)| format!("・{} ×{}", item_name(item_id), count))
            .collect::<Vec<_>>()
            .join("\n")
    };
    embed.field("合成に使える所持素材", value, false)
}

pub fn craft_components(owned: &[(String, i64)]) -> Vec<CreateActionRow> {
    let mut options: Vec<CreateSelectMenuOption> = owned
        .iter()
        .map(|(item_id, count)| {
            CreateSelectMenuOption::new(
                format!("{} ×{}", item_name(item_id), count),
                item_id.clone(),
            )
        })
        .collect();
    if options.is_empty() {
        options.push(CreateSelectMenuOption::new(
            "（素材がありません）",
            "__none__",
        ));
    }
    options.truncate(25);
    let first = CreateSelectMenu::new(
        "craft:first",
        CreateSelectMenuKind::String {
            options: options.clone(),
        },
    )
    .placeholder("素材1を選ぶ");
    let second = CreateSelectMenu::new("craft:second", CreateSelectMenuKind::String { options })
        .placeholder("素材2を選ぶ");
    vec![
        CreateActionRow::SelectMenu(first),
        CreateActionRow::SelectMenu(second),
        CreateActionRow::Buttons(vec![
            CreateButton::new("craft:now")
                .label("合成する")
                .style(ButtonStyle::Success),
            CreateButton::new("craft:commission")
                .label("委託する")
                .style(ButtonStyle::Primary),
        ]),
    ]
}

/// 合成パネルを進行する（Python 版 CraftView）。
pub async fn drive_craft_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    commission: bool,
) -> Result<(), Error> {
    let _ = commission;
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let mut first: Option<String> = None;
    let mut second: Option<String> = None;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            let owned = craftable_inventory(data, owner, now_secs());
            super::econ::disable_panel_v2(
                http,
                &message,
                &craft_embed(data, owner, now_secs(), commission),
                &craft_components(&owned),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "craft:first" | "craft:second" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                {
                    let value = values.first().cloned();
                    let slot = if interaction.data.custom_id == "craft:first" {
                        &mut first
                    } else {
                        &mut second
                    };
                    *slot = value.filter(|v| v != "__none__");
                }
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
            }
            "craft:now" | "craft:commission" => {
                let (Some(a), Some(b)) = (first.clone(), second.clone()) else {
                    respond_ephemeral(
                        http,
                        &interaction,
                        &craft_action_failed("素材を2つ選んでください。"),
                    )
                    .await?;
                    continue;
                };
                let is_craft = interaction.data.custom_id == "craft:now";
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let result = if is_craft {
                    execute_craft(data, owner, &a, &b)
                } else {
                    execute_commission(data, owner, &a, &b)
                };
                followup_text(http, &interaction, &result).await?;
            }
            _ => {}
        }
    }
}

/// /workshop: 工房パネルを開く（Python 版 general:workshop の代替入口）。
#[poise::command(slash_command)]
pub async fn workshop(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, png) = workshop_embed_with_image(data, owner, now_secs());
    let mut reply_builder = CreateReply::default()
        .embed(embed)
        .components(workshop_components());
    if let Some(bytes) = png {
        reply_builder =
            reply_builder.attachment(serenity::CreateAttachment::bytes(bytes, WORKSHOP_FILENAME));
    }
    let reply = ctx.send(reply_builder).await?;
    let message = reply.message().await?.into_owned();
    drive_workshop_panel(&ctx, data, message, owner).await
}

/// /craft: 合成パネルを開く（Python 版 general:craft の代替入口）。
#[poise::command(slash_command)]
pub async fn craft(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let owned = craftable_inventory(data, owner, now_secs());
    let (embed, png) = craft_embed_with_image(data, owner, now_secs(), false);
    let mut reply_builder = CreateReply::default()
        .embed(embed)
        .components(craft_components(&owned));
    if let Some(bytes) = png {
        reply_builder =
            reply_builder.attachment(serenity::CreateAttachment::bytes(bytes, CRAFT_FILENAME));
    }
    let reply = ctx.send(reply_builder).await?;
    let message = reply.message().await?.into_owned();
    drive_craft_panel(&ctx, data, message, owner, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_feature() -> (WorkshopFeature, ItemsFeature, PathBuf, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let pid = std::process::id();
        let ws_path = std::env::temp_dir().join(format!("agobot-ws-test-{pid}-{n}.json"));
        let item_path = std::env::temp_dir().join(format!("agobot-ws-items-{pid}-{n}.json"));
        let _ = std::fs::remove_file(&ws_path);
        let _ = std::fs::remove_file(&item_path);
        (
            WorkshopFeature::load_from(ws_path.clone(), StdRng::seed_from_u64(11)),
            ItemsFeature::load_from(item_path.clone(), StdRng::seed_from_u64(11)),
            ws_path,
            item_path,
        )
    }

    #[test]
    fn machine_production_claim_cycle() {
        let (mut ws, mut items, ws_path, item_path) = temp_feature();
        let t0 = 1_800_000_000;
        ws.add_machine("42", "small", t0).unwrap();
        // small は 4時間ごとに生産、貯蔵8時間分 = 最大2サイクル。
        let outcome = ws.claim_production("42", t0 + 9 * 3600, 1.0);
        assert_eq!(outcome.cycles, 2);
        let total: i64 = outcome.items.values().sum();
        assert_eq!(total, 2);
        for (item_id, count) in &outcome.items {
            items.add("42", item_id, *count, None, t0).unwrap();
        }
        assert_eq!(items.inventory("42", t0).values().sum::<i64>(), 2);
        // 受け取り直後は貯まっていない。
        assert_eq!(ws.claim_production("42", t0 + 9 * 3600, 1.0).cycles, 0);
        // 寿命は 36 - 2 = 34 サイクル残る。
        let machines = ws.machines("42");
        assert_eq!(machines.len(), 1);
        assert_eq!(machines[0].2, 34);
        let _ = std::fs::remove_file(ws_path);
        let _ = std::fs::remove_file(item_path);
    }

    #[test]
    fn commission_flow() {
        let (mut ws, mut items, ws_path, item_path) = temp_feature();
        let t0 = 1_800_000_000;
        // 加工機が無いと委託できない。
        items.add("42", "scrap", 4, None, t0).unwrap();
        assert_eq!(
            ws.start_commission(&mut items, "42", "scrap", "scrap", t0),
            Err("委託加工には加工機が必要です。".to_string())
        );
        ws.add_machine("42", "small", t0).unwrap();
        ws.start_commission(&mut items, "42", "scrap", "scrap", t0)
            .unwrap();
        assert_eq!(items.count("42", "scrap", t0), 2);
        // 完了前は受け取れない。
        assert!(ws
            .claim_commissions(&mut items, "42", t0 + 3600, 1.0)
            .is_empty());
        let results = ws.claim_commissions(&mut items, "42", t0 + 2 * 3600, 1.0);
        assert_eq!(results.len(), 1);
        assert_eq!(items.count("42", &results[0].item, t0), results[0].count);
        let _ = std::fs::remove_file(ws_path);
        let _ = std::fs::remove_file(item_path);
    }

    #[test]
    fn consume_inputs_requires_two_of_same() {
        let (mut items, path) = {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("agobot-ws-consume-{}-{n}.json", std::process::id()));
            let _ = std::fs::remove_file(&path);
            (
                ItemsFeature::load_from(path.clone(), StdRng::seed_from_u64(3)),
                path,
            )
        };
        let t0 = 1_800_000_000;
        items.add("42", "scrap", 1, None, t0).unwrap();
        assert_eq!(
            consume_inputs(&mut items, "42", "scrap", "scrap", t0),
            Err("スクラップが2個必要です。".to_string())
        );
        assert_eq!(items.count("42", "scrap", t0), 1);
        items.add("42", "scrap", 1, None, t0).unwrap();
        consume_inputs(&mut items, "42", "scrap", "scrap", t0).unwrap();
        assert_eq!(items.count("42", "scrap", t0), 0);
        let _ = std::fs::remove_file(path);
    }
}
