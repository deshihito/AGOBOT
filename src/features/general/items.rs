//! アイテムの Discord 配線（所持ストア＋購入/売却/使用/宝箱＋パネル）。
//! 元: core/general/items/items.py（ItemStore）
//!     core/general/items/cog.py（ItemsCog / ItemsView / ItemPickView）
//!
//! 呼び出し形態は Python 版に合わせる:
//! - 所持はユーザー単位・全ギルド共通。保存は data/items.json
//!   （環境変数 ITEMS_DATA_PATH で変更可）に Python 版と同じ形式
//!   {"users": {uid: {item_id: {"count", "expires"}}},
//!   "effects": {uid: {effect_id: expires}}} で持つ。
//! - パネルは /general の general:items の代替として /items で開く。
//!   買う/売る/使うは候補セレクト（ephemeral）→数量モーダル→実行、
//!   宝箱はその場で全開封する。
//! - コインの実移動は Data の LocalWallet 経由（Python 版 WalletCog
//!   _change_balance の CAS 経路に相当）。
//!
//! TODO(他配線への依存):
//! - transaction_history への記録は DB 配線時に追加する
//!   （LocalWallet 側の既存 TODO と同じ）。
//! - パネル画像（items_panel_png）は render_panel_png で描き、
//!   フォントが無い環境でのみテキスト Embed にフォールバックする。
//!
//! Python 版との差分:
//! - 保存のフラッシュは DirtyFlush（20件/60秒）でなく変更のたびに行う。
//! - 期限切れエントリの lazy 削除は参照時に行う（Python 版と同じ）。
//!   ただし保存形式の expires が解釈できない文字列だった場合は
//!   「期限切れ」として読み込む（Python 版は参照時に削除する）。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedFooter, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, Message,
};

use super::econ::{epoch_from_iso, followup_text, iso_from_epoch, now_secs, wait_owner_action};
use crate::features::game::lobby::prompt_modal;
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::game::hub::prison::format_remaining;
use crate::logic::general::items::{
    item_def, roll_box, stacked_effect_expiry, use_effect_message, BoxRoll, ItemKind, ITEM_DEFS,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::logic::support::emojis::SUCCESS;
use crate::logic::support::messages::{
    item_action_failed, COIN_UPDATE_FAILED_RETRY, ITEM_INVALID_INPUT, ITEM_NOT_FOUND,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// パネルの色（Python 版 ITEMS_COLOR）。
pub const ITEMS_COLOR: u32 = 0xE67E22;
/// パネルのフッター（Python 版 _ITEMS_FOOTER）。
pub const ITEMS_FOOTER: &str = "買えない素材は合成や宝箱で手に入ります。";
/// パネルのタイムアウト（Python 版 ItemsView の timeout=180）。
const PANEL_TIMEOUT: Duration = Duration::from_secs(180);

/// items.json の保存先（Python 版 ITEMS_DATA_PATH 優先）。
pub fn items_path() -> PathBuf {
    match std::env::var_os("ITEMS_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => crate::features::game::data_file("items.json"),
    }
}

/// 所持1件（Python 版 {"count", "expires"}）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ItemEntry {
    count: i64,
    /// 消費期限（Unix 秒）。None は無期限。
    expires: Option<i64>,
}

/// アイテム所持・効果の配線側ストア（Python 版 ItemStore）。
pub struct ItemsFeature {
    file: JsonStore,
    users: BTreeMap<String, BTreeMap<String, ItemEntry>>,
    /// 効果ID → 期限（Unix 秒）。
    effects: BTreeMap<String, BTreeMap<String, i64>>,
    rng: StdRng,
}

impl ItemsFeature {
    /// 既定の保存先で開く。
    pub fn load_default() -> Self {
        Self::load_from(items_path(), StdRng::from_entropy())
    }

    /// 保存先を指定して開く（テスト用に rng も差し替えられる）。
    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let (users, effects) = clean_state(file.state());
        Self {
            file,
            users,
            effects,
            rng,
        }
    }

    /// 状態を Python 版と同じ JSON 形式で保存する。
    fn sync(&mut self) {
        let mut user_pairs: Vec<(String, Json)> = Vec::new();
        for (uid, entries) in &self.users {
            let mut item_pairs: Vec<(String, Json)> = Vec::new();
            for (item_id, entry) in entries {
                let expires = match entry.expires {
                    Some(epoch) => Json::Str(iso_from_epoch(epoch as f64)),
                    None => Json::Null,
                };
                item_pairs.push((
                    item_id.clone(),
                    Json::Obj(vec![
                        ("count".to_string(), Json::Int(entry.count)),
                        ("expires".to_string(), expires),
                    ]),
                ));
            }
            user_pairs.push((uid.clone(), Json::Obj(item_pairs)));
        }
        let mut effect_pairs: Vec<(String, Json)> = Vec::new();
        for (uid, user_effects) in &self.effects {
            let pairs: Vec<(String, Json)> = user_effects
                .iter()
                .map(|(effect, expires)| {
                    (effect.clone(), Json::Str(iso_from_epoch(*expires as f64)))
                })
                .collect();
            effect_pairs.push((uid.clone(), Json::Obj(pairs)));
        }
        let root = Json::Obj(vec![
            ("users".to_string(), Json::Obj(user_pairs)),
            ("effects".to_string(), Json::Obj(effect_pairs)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    /// 期限切れの所持と効果を参照時に落とす（Python 版 _purge_user_locked）。
    fn purge_user(&mut self, user_id: &str, now: i64) {
        let mut changed = false;
        if let Some(entries) = self.users.get_mut(user_id) {
            let before = entries.len();
            entries.retain(|_, entry| entry.expires.map(|e| e > now).unwrap_or(true));
            changed |= entries.len() != before;
        }
        if self.users.get(user_id).map(|e| e.is_empty()) == Some(true) {
            self.users.remove(user_id);
            changed = true;
        }
        if let Some(user_effects) = self.effects.get_mut(user_id) {
            let before = user_effects.len();
            user_effects.retain(|_, expires| *expires > now);
            changed |= user_effects.len() != before;
        }
        if self.effects.get(user_id).map(|e| e.is_empty()) == Some(true) {
            self.effects.remove(user_id);
            changed = true;
        }
        if changed {
            self.sync();
        }
    }

    /// 所持数（期限切れは落とした後）。
    pub fn count(&mut self, user_id: &str, item_id: &str, now: i64) -> i64 {
        self.purge_user(user_id, now);
        self.users
            .get(user_id)
            .and_then(|entries| entries.get(item_id))
            .map(|entry| entry.count)
            .unwrap_or(0)
    }

    /// 所持一覧 {item_id: count}（期限切れは落とした後）。
    pub fn inventory(&mut self, user_id: &str, now: i64) -> BTreeMap<String, i64> {
        self.purge_user(user_id, now);
        self.users
            .get(user_id)
            .map(|entries| {
                entries
                    .iter()
                    .map(|(item_id, entry)| (item_id.clone(), entry.count))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 所持を増やす。新しい所持数を返す。
    pub fn add(
        &mut self,
        user_id: &str,
        item_id: &str,
        amount: i64,
        expires_at: Option<i64>,
        now: i64,
    ) -> Result<i64, String> {
        if item_def(item_id).is_none() {
            return Err("そのアイテムは存在しません。".to_string());
        }
        if amount <= 0 {
            return Err("数量を正しく入力してください。".to_string());
        }
        self.purge_user(user_id, now);
        let entry = self
            .users
            .entry(user_id.to_string())
            .or_default()
            .entry(item_id.to_string())
            .or_insert(ItemEntry {
                count: 0,
                expires: None,
            });
        entry.count += amount;
        if let Some(expires) = expires_at {
            entry.expires = Some(expires);
        }
        let held = entry.count;
        self.sync();
        Ok(held)
    }

    /// 所持を減らす。残りの所持数を返す。不足したら何も変えない。
    pub fn remove(
        &mut self,
        user_id: &str,
        item_id: &str,
        amount: i64,
        now: i64,
    ) -> Result<i64, String> {
        let definition =
            item_def(item_id).ok_or_else(|| "そのアイテムは存在しません。".to_string())?;
        if amount <= 0 {
            return Err("数量を正しく入力してください。".to_string());
        }
        self.purge_user(user_id, now);
        let held = self.count(user_id, item_id, now);
        if held < amount {
            return Err(format!("{}が不足しています。", definition.name));
        }
        let remaining = held - amount;
        if let Some(entries) = self.users.get_mut(user_id) {
            if remaining <= 0 {
                entries.remove(item_id);
            } else if let Some(entry) = entries.get_mut(item_id) {
                entry.count = remaining;
            }
        }
        if self.users.get(user_id).map(|e| e.is_empty()) == Some(true) {
            self.users.remove(user_id);
        }
        self.sync();
        Ok(remaining)
    }

    /// 効果の期限（Unix 秒）。発動していなければ None。
    pub fn effect_expires(&mut self, user_id: &str, effect_id: &str, now: i64) -> Option<i64> {
        self.purge_user(user_id, now);
        self.effects
            .get(user_id)
            .and_then(|user_effects| user_effects.get(effect_id))
            .copied()
    }

    /// 効果が発動中か。
    pub fn has_effect(&mut self, user_id: &str, effect_id: &str, now: i64) -> bool {
        self.effect_expires(user_id, effect_id, now).is_some()
    }

    /// 発動中の効果を消費する（Python 版 consume_effect）。消費できたら true。
    pub fn consume_effect(&mut self, user_id: &str, effect_id: &str, now: i64) -> bool {
        self.purge_user(user_id, now);
        let removed = self
            .effects
            .get_mut(user_id)
            .map(|user_effects| user_effects.remove(effect_id).is_some())
            .unwrap_or(false);
        if removed {
            if self.effects.get(user_id).map(|e| e.is_empty()) == Some(true) {
                self.effects.remove(user_id);
            }
            self.sync();
        }
        removed
    }

    /// 発動中の効果（効果ID, 期限）。期限の早い順。
    pub fn active_effects(&mut self, user_id: &str, now: i64) -> Vec<(String, i64)> {
        self.purge_user(user_id, now);
        let mut active: Vec<(String, i64)> = self
            .effects
            .get(user_id)
            .map(|user_effects| {
                user_effects
                    .iter()
                    .map(|(effect, expires)| (effect.clone(), *expires))
                    .collect()
            })
            .unwrap_or_default();
        active.sort_by_key(|(_, expires)| *expires);
        active
    }

    /// アイテムを1個使って能動効果を発動する。発動結果の文言を返す。
    pub fn use_item(&mut self, user_id: &str, item_id: &str, now: i64) -> Result<String, String> {
        let definition =
            item_def(item_id).ok_or_else(|| "そのアイテムは存在しません。".to_string())?;
        let message = use_effect_message(item_id)
            .ok_or_else(|| format!("{}は使う効果がありません。", definition.name))?;
        self.remove(user_id, item_id, 1, now)?;
        if let (Some(effect), Some(hours)) = (definition.effect, definition.duration_hours) {
            let current = self.effect_expires(user_id, effect, now);
            let expires = stacked_effect_expiry(now, current, hours as f64);
            self.effects
                .entry(user_id.to_string())
                .or_default()
                .insert(effect.to_string(), expires);
            self.sync();
        }
        Ok(message)
    }

    /// 宝箱を全て開ける。集約結果を返す（コインの実付与は呼び出し側）。
    pub fn open_boxes(&mut self, user_id: &str, now: i64) -> Result<BoxRoll, String> {
        let held = self.count(user_id, "treasure_box", now);
        if held <= 0 {
            return Err("宝箱を持っていません。".to_string());
        }
        self.remove(user_id, "treasure_box", held, now)?;
        let mut total = BoxRoll::default();
        for _ in 0..held {
            let roll = roll_box(&mut self.rng);
            total.coins += roll.coins;
            for (item_id, count) in roll.items {
                *total.items.entry(item_id).or_insert(0) += count;
            }
        }
        let items: Vec<(&'static str, i64)> = total.items.iter().map(|(k, v)| (*k, *v)).collect();
        for (item_id, count) in items {
            self.add(user_id, item_id, count, None, now)?;
        }
        Ok(BoxRoll {
            coins: total.coins,
            items: total.items.clone(),
        })
    }

    /// open_boxes の巻き戻し（コイン付与に失敗したとき用）。
    pub fn rollback_open(&mut self, user_id: &str, opened: i64, roll: &BoxRoll, now: i64) {
        for (item_id, count) in &roll.items {
            let _ = self.remove(user_id, item_id, *count, now);
        }
        let _ = self.add(user_id, "treasure_box", opened, None, now);
    }
}

/// Python 版 _clean_state: 保存 JSON を内部状態へ寄せる。
#[allow(clippy::type_complexity)]
fn clean_state(
    raw: &Json,
) -> (
    BTreeMap<String, BTreeMap<String, ItemEntry>>,
    BTreeMap<String, BTreeMap<String, i64>>,
) {
    let mut users: BTreeMap<String, BTreeMap<String, ItemEntry>> = BTreeMap::new();
    let mut effects: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    if let Some(Json::Obj(user_map)) = raw.get("users") {
        for (uid, entries) in user_map {
            let Json::Obj(item_map) = entries else {
                continue;
            };
            let mut cleaned: BTreeMap<String, ItemEntry> = BTreeMap::new();
            for (item_id, entry) in item_map {
                if item_def(item_id).is_none() {
                    continue;
                }
                let Some(count) = entry.get("count").and_then(json_i64) else {
                    continue;
                };
                if count <= 0 {
                    continue;
                }
                let expires = match entry.get("expires") {
                    Some(Json::Str(text)) => {
                        Some(epoch_from_iso(text).map(|e| e as i64).unwrap_or(i64::MIN))
                    }
                    _ => None,
                };
                cleaned.insert(item_id.clone(), ItemEntry { count, expires });
            }
            if !cleaned.is_empty() {
                users.insert(uid.clone(), cleaned);
            }
        }
    }
    if let Some(Json::Obj(effect_map)) = raw.get("effects") {
        for (uid, user_effects) in effect_map {
            let Json::Obj(pairs) = user_effects else {
                continue;
            };
            let mut cleaned: BTreeMap<String, i64> = BTreeMap::new();
            for (effect_id, expires) in pairs {
                if let Json::Str(text) = expires {
                    let epoch = epoch_from_iso(text).map(|e| e as i64).unwrap_or(i64::MIN);
                    cleaned.insert(effect_id.clone(), epoch);
                }
            }
            if !cleaned.is_empty() {
                effects.insert(uid.clone(), cleaned);
            }
        }
    }
    (users, effects)
}

/// Json の値を Python の int() 相当（float は切り捨て）で読む。
fn json_i64(value: &Json) -> Option<i64> {
    match value {
        Json::Int(v) => Some(*v),
        Json::Num(v) => Some(*v as i64),
        Json::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

/// アイテム名（定義が無ければ ID そのまま。Python 版 economy_helpers.item_name）。
pub fn item_name(item_id: &str) -> String {
    item_def(item_id)
        .map(|d| d.name.to_string())
        .unwrap_or_else(|| item_id.to_string())
}

// ---------------------------------------------------------------------------
// 実行部（Python 版 ItemsCog.execute_*）
// ---------------------------------------------------------------------------

/// アイテムを買う（Python 版 execute_buy）。
pub fn execute_buy(data: &Data, user_id: u64, item_id: &str, count: i64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return item_action_failed(&blocked);
    }
    let Some(definition) = item_def(item_id) else {
        return item_action_failed("そのアイテムは存在しません。");
    };
    if !definition.purchasable {
        return item_action_failed(&format!("{}はショップでは買えません。", definition.name));
    }
    if count <= 0 {
        return item_action_failed("数量を正しく入力してください。");
    }
    let total = definition.price * count;
    match data.wallet.change_balance(user_id, -total, true) {
        ChangeOutcome::Insufficient => item_action_failed("コインが不足しています。"),
        ChangeOutcome::Failed => item_action_failed(COIN_UPDATE_FAILED_RETRY),
        ChangeOutcome::Updated(balance) => {
            let held = {
                let mut items = data.items.lock().unwrap();
                items.add(&user_id.to_string(), item_id, count, None, now_secs())
            };
            match held {
                Ok(held) => format!(
                    "{SUCCESS} **{}を買いました**\n{} AGO で {} 個（所持: {} 個）\nコイン残高: {} AGO",
                    definition.name,
                    fmt_thousands(total),
                    count,
                    held,
                    fmt_thousands(balance)
                ),
                Err(error) => {
                    match data.wallet.change_balance(user_id, total, false) {
                        ChangeOutcome::Updated(_) => item_action_failed(&error),
                        _ => item_action_failed(
                            "購入に失敗し、コインの返金もできませんでした。\
                             お手数ですが運営へ連絡してください（記録は残してあります）。",
                        ),
                    }
                }
            }
        }
    }
}

/// アイテムを売る（Python 版 execute_sell）。
pub fn execute_sell(data: &Data, user_id: u64, item_id: &str, count: i64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return item_action_failed(&blocked);
    }
    let Some(definition) = item_def(item_id) else {
        return item_action_failed("そのアイテムは存在しません。");
    };
    if count <= 0 {
        return item_action_failed("数量を正しく入力してください。");
    }
    let total = definition.sell_price() * count;
    let uid = user_id.to_string();
    let now = now_secs();
    {
        let mut items = data.items.lock().unwrap();
        if let Err(error) = items.remove(&uid, item_id, count, now) {
            return item_action_failed(&error);
        }
    }
    match data
        .wallet
        .change_balance_with(user_id, total, false, Some(0))
    {
        ChangeOutcome::Updated(balance) => {
            let held = {
                let mut items = data.items.lock().unwrap();
                items.count(&uid, item_id, now)
            };
            format!(
                "{SUCCESS} **{}を売りました**\n{} 個 → **{} AGO**（所持: {} 個）\nコイン残高: {} AGO",
                definition.name,
                count,
                fmt_thousands(total),
                held,
                fmt_thousands(balance)
            )
        }
        _ => {
            let mut items = data.items.lock().unwrap();
            let _ = items.add(&uid, item_id, count, None, now);
            item_action_failed("コインの更新に失敗したため、売却を取り消しました。")
        }
    }
}

/// アイテムを使う（Python 版 execute_use）。
pub fn execute_use(data: &Data, user_id: u64, item_id: &str) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return item_action_failed(&blocked);
    }
    let mut items = data.items.lock().unwrap();
    match items.use_item(&user_id.to_string(), item_id, now_secs()) {
        Ok(message) => format!("{SUCCESS} {message}"),
        Err(error) => item_action_failed(&error),
    }
}

/// 宝箱を全て開ける（Python 版 execute_open_boxes）。
pub fn execute_open_boxes(data: &Data, user_id: u64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return item_action_failed(&blocked);
    }
    let uid = user_id.to_string();
    let now = now_secs();
    let opened = {
        let mut items = data.items.lock().unwrap();
        items.count(&uid, "treasure_box", now)
    };
    let roll = {
        let mut items = data.items.lock().unwrap();
        match items.open_boxes(&uid, now) {
            Ok(roll) => roll,
            Err(error) => return item_action_failed(&error),
        }
    };
    let mut balance: Option<i64> = None;
    if roll.coins > 0 {
        match data
            .wallet
            .change_balance_with(user_id, roll.coins, false, Some(0))
        {
            ChangeOutcome::Updated(new_balance) => balance = Some(new_balance),
            _ => {
                let mut items = data.items.lock().unwrap();
                items.rollback_open(&uid, opened, &roll, now);
                return item_action_failed("コインの更新に失敗したため、開封を取り消しました。");
            }
        }
    }
    let mut lines = vec![format!("🎁 **宝箱を {opened} 個開けました**")];
    if roll.coins > 0 {
        lines.push(format!("コイン: **{} AGO**", fmt_thousands(roll.coins)));
    }
    for (item_id, count) in &roll.items {
        lines.push(format!("・{} ×{}", item_name(item_id), count));
    }
    if let Some(balance) = balance {
        lines.push(format!("コイン残高: {} AGO", fmt_thousands(balance)));
    }
    if roll.coins <= 0 && roll.items.is_empty() {
        lines.push("中身は空でした。".to_string());
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// パネル（Python 版 ItemsView / ItemPickView）
// ---------------------------------------------------------------------------

/// ショップ行（素材ほか / 効果・消費）。Python 版 _shop_lines と同じ並び。
fn shop_lines() -> (Vec<String>, Vec<String>) {
    let mut plain = Vec::new();
    let mut consumables = Vec::new();
    for definition in ITEM_DEFS {
        if !definition.purchasable {
            continue;
        }
        let mut sub = format!("売却 {} AGO", fmt_thousands(definition.sell_price()));
        let line = format!(
            "・{} — **{} AGO**（{}）",
            definition.name,
            fmt_thousands(definition.price),
            sub
        );
        if definition.kind == ItemKind::Consumable {
            sub.push_str(&format!("／{}", definition.desc));
            consumables.push(format!(
                "・{} — **{} AGO**（{}）",
                definition.name,
                fmt_thousands(definition.price),
                sub
            ));
        } else {
            plain.push(line);
        }
    }
    (plain, consumables)
}

/// 効果ID → 表示名（その効果を持つアイテムの名前。Python 版 _effect_rows）。
fn effect_label(effect_id: &str) -> String {
    ITEM_DEFS
        .iter()
        .find(|d| d.effect == Some(effect_id))
        .map(|d| d.name.to_string())
        .unwrap_or_else(|| effect_id.to_string())
}

/// パネル画像のファイル名（Python 版 ITEMS_FILENAME）。
pub const ITEMS_FILENAME: &str = "items_panel.png";
/// パネル画像のアクセント色（Python 版 ITEMS_ACCENT）。
pub const ITEMS_ACCENT: (u8, u8, u8) = (230, 126, 34);

/// ショップの画像行（Python 版 _shop_rows と同じ並び・価格・説明）。
fn shop_rows() -> (
    Vec<crate::shared::economy_image::PanelRow>,
    Vec<crate::shared::economy_image::PanelRow>,
) {
    use crate::shared::economy_image::PanelRow;
    let mut plain = Vec::new();
    let mut consumables = Vec::new();
    for definition in ITEM_DEFS {
        if !definition.purchasable {
            continue;
        }
        let mut sub = format!("売却 {} AGO", fmt_thousands(definition.sell_price()));
        let row = PanelRow::new(
            definition.name,
            format!("{} AGO", fmt_thousands(definition.price)),
        );
        if definition.kind == ItemKind::Consumable {
            sub.push_str(&format!("／{}", definition.desc));
            consumables.push(row.with_sub(sub));
        } else {
            plain.push(row.with_sub(sub));
        }
    }
    (plain, consumables)
}

/// アイテムパネルの画像（Python 版 items_panel_png）。
/// フォントが読めない環境では None（テキスト版にフォールバック）。
pub fn items_panel_png(items: &Mutex<ItemsFeature>, user_id: u64, now: i64) -> Option<Vec<u8>> {
    use crate::shared::economy_image::{render_panel_png, PanelRow, PanelSection};
    let font = crate::features::game::board::load_board_font()?;
    let mut items = items.lock().unwrap();
    let uid = user_id.to_string();
    let inventory = items.inventory(&uid, now);
    let inventory_rows: Vec<PanelRow> = inventory
        .iter()
        .map(|(item_id, count)| PanelRow::new(item_name(item_id), format!("×{count}")))
        .collect();
    let mut sections = vec![PanelSection::new(
        Some("所持アイテム".to_string()),
        inventory_rows,
    )];
    let effects = items.active_effects(&uid, now);
    if !effects.is_empty() {
        let rows: Vec<PanelRow> = effects
            .iter()
            .map(|(effect_id, expires)| {
                PanelRow::new(
                    effect_label(effect_id),
                    format!("あと{}", format_remaining((*expires - now).max(0) as f64)),
                )
            })
            .collect();
        sections.push(PanelSection::new(Some("発動中の効果".to_string()), rows));
    }
    drop(items);
    let (plain, consumables) = shop_rows();
    if !plain.is_empty() {
        let columns = if plain.len() > 10 { 2 } else { 1 };
        sections.push(PanelSection::with_columns(
            Some("ショップ（素材ほか）".to_string()),
            plain,
            columns,
        ));
    }
    if !consumables.is_empty() {
        let columns = if consumables.len() > 10 { 2 } else { 1 };
        sections.push(PanelSection::with_columns(
            Some("ショップ（効果・消費）".to_string()),
            consumables,
            columns,
        ));
    }
    Some(render_panel_png(
        &font,
        "アイテム",
        &sections,
        ITEMS_ACCENT,
        "",
        "",
        None,
        &std::collections::HashMap::new(),
        "データがありません。",
        "items-panel",
    ))
}

/// パネルの (Embed, 添付) を返す。画像が描ければ画像版 Embed＋添付、
/// 描けなければ従来のテキスト Embed（Python 版 _items_embed の切替）。
pub fn items_embed_with_image(
    items: &Mutex<ItemsFeature>,
    user_id: u64,
    now: i64,
) -> (CreateEmbed, Option<serenity::CreateAttachment>) {
    match items_panel_png(items, user_id, now) {
        Some(png) => {
            let embed = CreateEmbed::new()
                .title("アイテム")
                .color(ITEMS_COLOR)
                .image(format!("attachment://{ITEMS_FILENAME}"))
                .footer(CreateEmbedFooter::new(ITEMS_FOOTER));
            (
                embed,
                Some(serenity::CreateAttachment::bytes(png, ITEMS_FILENAME)),
            )
        }
        None => (items_embed(items, user_id, now), None),
    }
}

/// アイテムパネルの Embed（Python 版 _items_embed のテキスト版）。
pub fn items_embed(items: &Mutex<ItemsFeature>, user_id: u64, now: i64) -> CreateEmbed {
    let mut items = items.lock().unwrap();
    let uid = user_id.to_string();
    let inventory = items.inventory(&uid, now);
    let mut embed = CreateEmbed::new()
        .title("アイテム")
        .color(ITEMS_COLOR)
        .footer(CreateEmbedFooter::new(ITEMS_FOOTER));
    if inventory.is_empty() {
        embed = embed.field("所持アイテム", "（なし）", false);
    } else {
        let lines: Vec<String> = inventory
            .iter()
            .map(|(item_id, count)| format!("・{} ×{}", item_name(item_id), count))
            .collect();
        embed = embed.field("所持アイテム", lines.join("\n"), false);
    }
    let effects = items.active_effects(&uid, now);
    if !effects.is_empty() {
        let lines: Vec<String> = effects
            .iter()
            .map(|(effect_id, expires)| {
                format!(
                    "・{}（あと{}）",
                    effect_label(effect_id),
                    format_remaining((*expires - now).max(0) as f64)
                )
            })
            .collect();
        embed = embed.field("発動中の効果", lines.join("\n"), false);
    }
    let (plain, consumables) = shop_lines();
    if !plain.is_empty() {
        embed = embed.field("ショップ（素材ほか）", plain.join("\n"), false);
    }
    if !consumables.is_empty() {
        embed = embed.field("ショップ（効果・消費）", consumables.join("\n"), false);
    }
    embed
}

pub fn items_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("items:buy")
            .label("買う")
            .style(ButtonStyle::Success),
        CreateButton::new("items:sell")
            .label("売る")
            .style(ButtonStyle::Primary),
        CreateButton::new("items:use")
            .label("使う")
            .style(ButtonStyle::Secondary),
        CreateButton::new("items:open_box")
            .label("宝箱を開ける")
            .style(ButtonStyle::Danger),
    ])]
}

/// 買う/売る/使うの候補セレクトの選択肢（Python 版 _item_pick_options）。
fn pick_options(
    items: &Mutex<ItemsFeature>,
    user_id: u64,
    action: &str,
    now: i64,
) -> Vec<CreateSelectMenuOption> {
    let mut options = Vec::new();
    if action == "buy" {
        for definition in ITEM_DEFS {
            if !definition.purchasable {
                continue;
            }
            options.push(CreateSelectMenuOption::new(
                format!(
                    "{} — {} AGO",
                    definition.name,
                    fmt_thousands(definition.price)
                ),
                definition.id,
            ));
        }
    } else {
        let mut items = items.lock().unwrap();
        let inventory = items.inventory(&user_id.to_string(), now);
        for (item_id, count) in &inventory {
            let suffix = if action == "sell" {
                match item_def(item_id) {
                    Some(d) => format!("（売却 {} AGO）", fmt_thousands(d.sell_price())),
                    None => String::new(),
                }
            } else {
                String::new()
            };
            options.push(CreateSelectMenuOption::new(
                format!("{} ×{}{}", item_name(item_id), count, suffix),
                item_id.clone(),
            ));
        }
    }
    options.truncate(25);
    options
}

fn action_title(action: &str) -> &'static str {
    match action {
        "buy" => "アイテムを買う",
        "sell" => "アイテムを売る",
        _ => "アイテムを使う",
    }
}

fn pick_title(action: &str) -> &'static str {
    match action {
        "buy" => "買うアイテムを選択",
        "sell" => "売るアイテムを選択",
        _ => "使うアイテムを選択",
    }
}

/// 数量入力の解釈（Python 版 ItemQuantityModal.on_submit）。
/// カンマ除去・空欄は "1"。不正なら None。
fn parse_count(raw: &str) -> Option<i64> {
    let cleaned: String = raw.chars().filter(|c| *c != ',').collect();
    let cleaned = cleaned.trim();
    let text = if cleaned.is_empty() { "1" } else { cleaned };
    text.parse::<i64>().ok().filter(|count| *count > 0)
}

/// 買う/売る/使うの候補セレクト→数量モーダルの流れ（Python 版 ItemPickView）。
pub async fn run_pick_flow(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    action: &'static str,
) -> Result<(), Error> {
    let owner = source.user_id();
    let options = pick_options(&data.items, owner, action, now_secs());
    if options.is_empty() {
        source
            .respond_ephemeral(http, "対象のアイテムがありません。")
            .await?;
        return Ok(());
    }
    let select = CreateSelectMenu::new("items:pick", CreateSelectMenuKind::String { options })
        .placeholder("アイテムを選択してください");
    let Some(message) = source
        .respond_with(
            http,
            Some(pick_title(action).to_string()),
            None,
            vec![CreateActionRow::SelectMenu(select)],
            Vec::new(),
            true,
        )
        .await
    else {
        return Ok(());
    };
    let shard = http.shard.clone();
    let Some(picked) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await else {
        return Ok(());
    };
    let serenity::ComponentInteractionDataKind::StringSelect { values } = &picked.data.kind else {
        return Ok(());
    };
    let Some(item_id) = values.first().cloned() else {
        return Ok(());
    };
    let modal = CreateModal::new(
        "items:quantity",
        format!("{}: {}", action_title(action), item_name(&item_id)),
    )
    .components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Short, "数量", "amount")
            .placeholder(if action == "use" {
                "使う場合は1固定です"
            } else {
                "例: 1（半角数字）"
            })
            .value("1")
            .required(false),
    )]);
    let Some(submit) = prompt_modal(
        http,
        &shard,
        &picked,
        modal,
        "items:quantity",
        owner,
        PANEL_TIMEOUT,
    )
    .await
    else {
        return Ok(());
    };
    let raw = crate::features::support::modal_value(&submit, "amount");
    let Some(count) = parse_count(&raw) else {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(ITEM_INVALID_INPUT)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let result = match action {
        "buy" => execute_buy(data, owner, &item_id, count),
        "sell" => execute_sell(data, owner, &item_id, count),
        _ => execute_use(data, owner, &item_id),
    };
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(result),
            ),
        )
        .await?;
    Ok(())
}

/// アイテムパネルを進行する（Python 版 ItemsView）。
/// 呼び出し側が送ったメッセージに対してボタン操作を受ける。
pub async fn drive_items_panel(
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
            super::econ::disable_panel_v2(
                http,
                &message,
                &items_embed(&data.items, owner, now_secs()),
                &items_components(),
            )
            .await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "items:buy" => {
                run_pick_flow(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    "buy",
                )
                .await?
            }
            "items:sell" => {
                run_pick_flow(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    "sell",
                )
                .await?
            }
            "items:use" => {
                run_pick_flow(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    "use",
                )
                .await?
            }
            "items:open_box" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let result = execute_open_boxes(data, owner);
                followup_text(http, &interaction, &result).await?;
            }
            _ => {}
        }
    }
}

/// アイテム名＋数量のモーダルで売却する（マネーパネルの「売る」用。
/// Python 版 ItemAmountModal(action="sell")）。
pub async fn run_sell_modal(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
) -> Result<(), Error> {
    let owner = source.user_id();
    let modal = CreateModal::new("items:amount_sell", "アイテムを売る").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "アイテム名", "item")
                .placeholder("例: スクラップ")
                .required(true),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "数量", "amount")
                .placeholder("例: 1（半角数字）")
                .value("1")
                .required(false),
        ),
    ]);
    let Some(submit) = source
        .prompt_modal(http, modal, "items:amount_sell", PANEL_TIMEOUT.as_secs())
        .await
    else {
        return Ok(());
    };
    let item_text = crate::features::support::modal_value(&submit, "item");
    let Some(item_id) = crate::logic::general::items::resolve_item_id(&item_text) else {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(ITEM_NOT_FOUND)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let raw = crate::features::support::modal_value(&submit, "amount");
    let Some(count) = parse_count(&raw) else {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(ITEM_INVALID_INPUT)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let result = execute_sell(data, owner, item_id, count);
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(result),
            ),
        )
        .await?;
    Ok(())
}

/// /items: アイテムパネルを開く（Python 版 general:items の代替入口）。
#[poise::command(slash_command)]
pub async fn items(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, attachment) = items_embed_with_image(&data.items, owner, now_secs());
    let mut reply_builder = CreateReply::default()
        .embed(embed)
        .components(items_components());
    if let Some(file) = attachment {
        reply_builder = reply_builder.attachment(file);
    }
    let reply = ctx.send(reply_builder).await?;
    let message = reply.message().await?.into_owned();
    drive_items_panel(ctx.serenity_context(), data, message, owner).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_feature() -> (ItemsFeature, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("agobot-items-test-{}-{n}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (
            ItemsFeature::load_from(path.clone(), StdRng::seed_from_u64(7)),
            path,
        )
    }

    #[test]
    fn add_remove_and_persistence() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        assert_eq!(feature.add("42", "scrap", 3, None, now), Ok(3));
        assert_eq!(feature.count("42", "scrap", now), 3);
        assert_eq!(feature.remove("42", "scrap", 2, now), Ok(1));
        assert_eq!(
            feature.remove("42", "scrap", 2, now),
            Err("スクラップが不足しています。".to_string())
        );
        drop(feature);
        let mut reopened = ItemsFeature::load_from(path.clone(), StdRng::seed_from_u64(7));
        assert_eq!(reopened.count("42", "scrap", now), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn use_item_activates_and_stacks_effect() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        feature.add("42", "fee_pass", 2, None, now).unwrap();
        let message = feature.use_item("42", "fee_pass", now).unwrap();
        assert!(message.contains("手数料パスを使いました"));
        assert!(feature.has_effect("42", "fee_discount", now));
        // 2回目は期限が積み増される（24時間×2）。
        feature.use_item("42", "fee_pass", now).unwrap();
        assert_eq!(
            feature.effect_expires("42", "fee_discount", now),
            Some(now + 48 * 3600)
        );
        // 効果の無いアイテムは使えない。
        feature.add("42", "scrap", 1, None, now).unwrap();
        assert_eq!(
            feature.use_item("42", "scrap", now),
            Err("スクラップは使う効果がありません。".to_string())
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn expired_entries_are_purged() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        feature
            .add("42", "scrap", 5, Some(now - 10), now - 100)
            .unwrap();
        assert_eq!(feature.count("42", "scrap", now), 0);
        assert!(feature.inventory("42", now).is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn open_boxes_moves_items_and_rolls_back() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        assert_eq!(
            feature.open_boxes("42", now).unwrap_err(),
            "宝箱を持っていません。"
        );
        feature.add("42", "treasure_box", 3, None, now).unwrap();
        let roll = feature.open_boxes("42", now).unwrap();
        assert_eq!(feature.count("42", "treasure_box", now), 0);
        // コイン行は常時当たるため coins は 3 個分の範囲内。
        assert!((90..=900).contains(&roll.coins));
        for (item_id, count) in &roll.items {
            assert_eq!(feature.count("42", item_id, now), *count);
        }
        feature.rollback_open("42", 3, &roll, now);
        assert_eq!(feature.count("42", "treasure_box", now), 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn parse_count_accepts_commas_and_defaults() {
        assert_eq!(parse_count("1,000"), Some(1000));
        assert_eq!(parse_count(""), Some(1));
        assert_eq!(parse_count(" 3 "), Some(3));
        assert_eq!(parse_count("0"), None);
        assert_eq!(parse_count("abc"), None);
    }
}
