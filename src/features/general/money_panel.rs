//! マネーパネル配線（原本: src/core/general/money_panel/cog.py +
//! starter.py + daily_bonus.py）。
//!
//! カテゴリ切替つき統合パネル。スターター／デイリーボーナスの受け取り記録は
//! Python 版と同形式の JSON（data/starter.json / data/daily_bonus.json）。
//! ステータスは Python 版と同じく白基調のステータスカード PNG
//! （status_panel_png）を添付し、フォントが無い環境ではテキスト Embed
//! へフォールバックする。
//! パネルは /general のマネージャンルから開くのが Python 版の形態で、
//! /general パネル本体は別バッチのため、本バッチでは /money も入口にする。
//!
//! 採掘・宝くじ・ガチャ・クランは wiring-rest2 バッチで接続済み。
//! ロールショップ・プレイヤー状況・コイン保有ランキング・日報DM と
//! ギャンブル系ボタンは dispatch 委譲で接続済み。
//! TODO: 取引履歴（starter_grant / daily_bonus）は DB 依存のため未記録。

use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use super::circulation;
use super::econ::{
    disable_components, followup_text, followup_text_ephemeral, iso_from_epoch, jst_date_string,
    jst_day_number, now_secs, wait_owner_action,
};
use super::items;
use super::lottery;
use super::market;
use super::mining;
use super::pay;
use super::role_shop;
use super::workshop;
use crate::features::game::board::load_board_font;
use crate::features::game::hub;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::prison_block;
use crate::features::game::{clan, gacha};
use crate::features::{Context, Data, Error};
use crate::logic::game::hub::prison::format_remaining;
use crate::logic::general::economy_helpers::fmt_tokens;
use crate::logic::general::items::{ITEM_DEFS, WORKSHOP_HASTE_EFFECT};
use crate::logic::general::market::TOKEN_NAME;
use crate::logic::general::money_panel::{
    daily_claimed_today, roll_daily_box, BOX_ITEM_ID, DAILY_BONUS_COINS, GUIDE_BALANCE_THRESHOLD,
    STARTER_COINS, STARTER_SCRAPS, STARTER_SCRAP_ITEM,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::logic::support::messages::CLAIM_FAILED_RETRY;
use crate::shared::economy_image::{render_panel_png, PanelHero, PanelRow, PanelSection};
use crate::shared::image::TextFont;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);

/// ステータス PNG のファイル名（Python 版 STATUS_FILENAME）。
pub const STATUS_FILENAME: &str = "money_status.png";
/// ステータス PNG のアクセント色（Python 版 MONEY_ACCENT）。
const MONEY_ACCENT: (u8, u8, u8) = (217, 164, 32);

pub const CATEGORIES: [(&str, &str); 6] = [
    ("home", "概要"),
    ("market", "市場（交換）"),
    ("items", "アイテム"),
    ("craft", "合成・工房（生産）"),
    ("play", "あそぶ"),
    ("more", "その他"),
];

const UNAVAILABLE: &str = "この機能は現在利用できません。";

/// スターター／デイリーの受け取り記録ストア。
pub struct ClaimStores {
    starter: JsonStore,
    daily: JsonStore,
    rng: StdRng,
}

impl ClaimStores {
    pub fn load_default() -> Self {
        let starter_path = std::env::var("STARTER_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/starter.json"));
        let daily_path = std::env::var("DAILY_BONUS_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/daily_bonus.json"));
        Self::load_from(starter_path, daily_path, StdRng::from_entropy())
    }

    pub fn load_from(starter_path: PathBuf, daily_path: PathBuf, rng: StdRng) -> Self {
        Self {
            starter: JsonStore::load_with(starter_path, DirtyFlush::new(1, Duration::from_secs(0))),
            daily: JsonStore::load_with(daily_path, DirtyFlush::new(1, Duration::from_secs(0))),
            rng,
        }
    }

    pub fn starter_claimed(&self, user_id: u64) -> bool {
        let uid = user_id.to_string();
        self.starter
            .state()
            .get("users")
            .and_then(|users| users.get(&uid))
            .is_some()
    }

    fn section_pairs(store: &JsonStore, key: &str) -> Vec<(String, Json)> {
        match store.state().get(key) {
            Some(Json::Obj(pairs)) => pairs.clone(),
            _ => Vec::new(),
        }
    }

    fn try_claim_starter(&mut self, user_id: u64) -> bool {
        if self.starter_claimed(user_id) {
            return false;
        }
        let uid = user_id.to_string();
        let claimed_at = iso_from_epoch(now_secs() as f64);
        let mut users = Self::section_pairs(&self.starter, "users");
        users.retain(|(key, _)| key != &uid);
        users.push((
            uid,
            Json::Obj(vec![("claimed_at".to_string(), Json::Str(claimed_at))]),
        ));
        self.starter.update(|root| {
            *root = Json::Obj(vec![("users".to_string(), Json::Obj(users))]);
        });
        self.starter.flush();
        true
    }

    fn unclaim_starter(&mut self, user_id: u64) {
        let uid = user_id.to_string();
        let mut users = Self::section_pairs(&self.starter, "users");
        users.retain(|(key, _)| key != &uid);
        self.starter.update(|root| {
            *root = Json::Obj(vec![("users".to_string(), Json::Obj(users))]);
        });
        self.starter.flush();
    }

    pub fn daily_claimed(&self, user_id: u64, today: &str) -> bool {
        let uid = user_id.to_string();
        let claimed = Self::section_pairs(&self.daily, "claimed");
        let last = claimed
            .iter()
            .find(|(key, _)| key == &uid)
            .and_then(|(_, value)| match value {
                Json::Str(text) => Some(text.as_str()),
                _ => None,
            });
        daily_claimed_today(last, today)
    }

    fn try_claim_daily(&mut self, user_id: u64, today: &str) -> bool {
        if self.daily_claimed(user_id, today) {
            return false;
        }
        let uid = user_id.to_string();
        let mut claimed = Self::section_pairs(&self.daily, "claimed");
        claimed.retain(|(key, _)| key != &uid);
        claimed.push((uid, Json::Str(today.to_string())));
        self.daily.update(|root| {
            *root = Json::Obj(vec![("claimed".to_string(), Json::Obj(claimed))]);
        });
        self.daily.flush();
        true
    }

    fn unclaim_daily(&mut self, user_id: u64) {
        let uid = user_id.to_string();
        let mut claimed = Self::section_pairs(&self.daily, "claimed");
        claimed.retain(|(key, _)| key != &uid);
        self.daily.update(|root| {
            *root = Json::Obj(vec![("claimed".to_string(), Json::Obj(claimed))]);
        });
        self.daily.flush();
    }

    fn roll_box(&mut self) -> bool {
        roll_daily_box(&mut self.rng)
    }
}

/// スターター受け取り（Python 版 claim_starter）。
pub fn claim_starter(data: &Data, user_id: u64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return blocked;
    }
    {
        let mut money = data.money.lock().unwrap();
        if !money.try_claim_starter(user_id) {
            return "スターターは受け取り済みです。".to_string();
        }
    }
    match data
        .wallet
        .change_balance_with(user_id, STARTER_COINS, false, Some(NEW_USER_BALANCE))
    {
        ChangeOutcome::Updated(_) => {}
        _ => {
            let mut money = data.money.lock().unwrap();
            money.unclaim_starter(user_id);
            return CLAIM_FAILED_RETRY.to_string();
        }
    }
    {
        let mut items = data.items.lock().unwrap();
        let _ = items.add(
            &user_id.to_string(),
            STARTER_SCRAP_ITEM,
            STARTER_SCRAPS,
            None,
            now_secs(),
        );
    }
    format!(
        "🎁 **スターターを受け取りました！** {} AGO と スクラップ×{} を付与しました。",
        fmt_thousands(STARTER_COINS),
        STARTER_SCRAPS
    )
}

/// デイリーボーナス受け取り（Python 版 claim_daily_bonus）。
pub fn claim_daily_bonus(data: &Data, user_id: u64) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return blocked;
    }
    let today = jst_date_string(now_secs() as f64);
    {
        let mut money = data.money.lock().unwrap();
        if !money.try_claim_daily(user_id, &today) {
            return "今日のボーナスは受け取り済みです。".to_string();
        }
    }
    match data
        .wallet
        .change_balance_with(user_id, DAILY_BONUS_COINS, false, Some(NEW_USER_BALANCE))
    {
        ChangeOutcome::Updated(_) => {}
        _ => {
            let mut money = data.money.lock().unwrap();
            money.unclaim_daily(user_id);
            return CLAIM_FAILED_RETRY.to_string();
        }
    }
    let box_granted = {
        let mut money = data.money.lock().unwrap();
        if money.roll_box() {
            let mut items = data.items.lock().unwrap();
            items
                .add(&user_id.to_string(), BOX_ITEM_ID, 1, None, now_secs())
                .is_ok()
        } else {
            false
        }
    };
    let mut message = format!(
        "🎁 **デイリーボーナスを受け取りました！** {} AGO",
        fmt_thousands(DAILY_BONUS_COINS)
    );
    if box_granted {
        message.push_str("＋宝箱×1");
    }
    message
}

/// パネル表示用のステータス（Python 版 collect_status の配線済み分）。
pub struct MoneyStatus {
    pub balance: i64,
    pub rate: Option<f64>,
    pub tokens: f64,
    pub total_assets: Option<i64>,
    pub items_total: i64,
    pub items_kinds: usize,
    pub boxes: i64,
    pub effects: Vec<(String, f64)>,
    pub machines: usize,
    pub pending_cycles: i64,
    pub min_cycles_left: Option<i64>,
    pub commissions_total: usize,
    pub commissions_ready: usize,
    pub streak_days: i64,
    pub workshop_ready: bool,
    pub session_kind: Option<&'static str>,
    pub prison_remaining: Option<f64>,
    pub starter_claimed: Option<bool>,
    pub daily_claimed: Option<bool>,
    /// 宝くじ（Python 版 lottery_pool / lottery_tickets / lottery_closes）。
    pub lottery_pool: Option<i64>,
    pub lottery_tickets: i64,
    pub lottery_closes: String,
    /// 採掘（Python 版 mining_session_left / mining_ready /
    /// mining_remaining / mining_pool）。session_left が None の間は行を出さない。
    pub mining_session_left: Option<i64>,
    pub mining_ready: bool,
    pub mining_remaining: f64,
    pub mining_pool: i64,
    /// 編成（Python 版 party_count）。
    pub party_count: Option<usize>,
}

pub fn collect_status(data: &Data, user_id: u64) -> MoneyStatus {
    let now = now_secs();
    let uid = user_id.to_string();
    let balance = data.wallet.balance(user_id).unwrap_or(NEW_USER_BALANCE);
    let (rate, tokens) = {
        let market = data.market.lock().unwrap();
        (Some(market.rate()), market.token_balance(user_id))
    };
    let total_assets = rate.map(|rate| balance + (tokens * rate) as i64);
    let (items_total, items_kinds, boxes, effects) = {
        let mut items = data.items.lock().unwrap();
        let inventory = items.inventory(&uid, now);
        let total: i64 = inventory.values().sum();
        let kinds = inventory.len();
        let boxes = inventory.get("treasure_box").copied().unwrap_or(0);
        let mut effects: Vec<(String, f64)> = items
            .active_effects(&uid, now)
            .into_iter()
            .map(|(effect_id, expires)| {
                let name = ITEM_DEFS
                    .iter()
                    .find(|def| def.effect == Some(effect_id.as_str()))
                    .map(|def| def.name.to_string())
                    .unwrap_or(effect_id);
                (name, (expires - now).max(0) as f64)
            })
            .collect();
        effects.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        (total, kinds, boxes, effects)
    };
    let (
        machines,
        pending_cycles,
        min_cycles_left,
        commissions_total,
        commissions_ready,
        streak_days,
        workshop_ready,
    ) = {
        let haste = {
            let mut items = data.items.lock().unwrap();
            items.has_effect(&uid, WORKSHOP_HASTE_EFFECT, now)
        };
        let time_scale = if haste { 2.0 } else { 1.0 };
        let mut workshop = data.workshop.lock().unwrap();
        let machine_list = workshop.machines(&uid);
        let pending = workshop.total_pending(&uid, now, time_scale);
        let min_left = machine_list.iter().map(|(_, _, left)| *left).min();
        let jobs = workshop.commissions(&uid);
        let ready = jobs
            .iter()
            .filter(|(_, _, ready_at)| *ready_at <= now)
            .count();
        let (days, _) = workshop.streak_status(&uid, jst_day_number(now as f64));
        (
            machine_list.len(),
            pending,
            min_left,
            jobs.len(),
            ready,
            days,
            pending > 0 || ready > 0,
        )
    };
    let session_kind = data.gambling.lock().unwrap().session_kind(user_id);
    let prison_remaining = {
        let mut store = data.prison.lock().unwrap();
        let status = store.status(user_id as i64, now as f64);
        if status.imprisoned {
            Some(status.remaining)
        } else {
            None
        }
    };
    let (starter_claimed, daily_claimed) = {
        let money = data.money.lock().unwrap();
        let today = jst_date_string(now as f64);
        (
            Some(money.starter_claimed(user_id)),
            Some(money.daily_claimed(user_id, &today)),
        )
    };
    let (lottery_pool, lottery_tickets, lottery_closes) = {
        let mut lottery = data.lottery.lock().unwrap();
        let round = lottery.state.current_round(now);
        let tickets = lottery.state.tickets_of(&uid, now);
        let (_, month, day) = super::econ::civil_from_days(jst_day_number(round.closes_at as f64));
        let jst_secs = (round.closes_at + 9 * 3600).rem_euclid(86_400);
        let closes = format!(
            "{month:02}/{day:02} {:02}:{:02}",
            jst_secs / 3600,
            (jst_secs % 3600) / 60
        );
        (Some(round.pool), tickets, closes)
    };
    let (mining_session_left, mining_ready, mining_remaining, mining_pool) = {
        let mut mining_feature = data.mining.lock().unwrap();
        let status = mining_feature.state.status(&uid, now as f64);
        let pool = data.gambling.lock().unwrap().pool_balance();
        (
            Some(status.session_left),
            status.cooldown_remaining <= 0.0,
            status.cooldown_remaining,
            pool,
        )
    };
    let party_count = {
        let gacha_feature = data.gacha.lock().unwrap();
        Some(gacha_feature.collection.party(&uid).len())
    };
    MoneyStatus {
        balance,
        rate,
        tokens,
        total_assets,
        items_total,
        items_kinds,
        boxes,
        effects,
        machines,
        pending_cycles,
        min_cycles_left,
        commissions_total,
        commissions_ready,
        streak_days,
        workshop_ready,
        session_kind,
        prison_remaining,
        starter_claimed,
        daily_claimed,
        lottery_pool,
        lottery_tickets,
        lottery_closes,
        mining_session_left,
        mining_ready,
        mining_remaining,
        mining_pool,
        party_count,
    }
}

fn next_step_line(status: &MoneyStatus) -> Option<String> {
    if status.prison_remaining.is_some() {
        return None;
    }
    if status.workshop_ready {
        return Some("🏭 工房で受け取りができます。".to_string());
    }
    if status.starter_claimed == Some(false) {
        return Some("🎁 スターターを受け取れます。".to_string());
    }
    if status.daily_claimed == Some(false) {
        return Some("🎁 今日のボーナスを受け取れます。".to_string());
    }
    if status.balance < GUIDE_BALANCE_THRESHOLD {
        return Some("まずは採掘と宝くじから始めてみてください。".to_string());
    }
    None
}

/// ステータス Embed（Python 版 status_embed のテキスト版）。
pub fn status_embed(status: &MoneyStatus) -> CreateEmbed {
    let mut embed = CreateEmbed::new().title("マネーパネル").colour(0xF39C12);
    if let Some(step) = next_step_line(status) {
        embed = embed.description(step);
    }
    embed = embed.field(
        "AGOコイン",
        format!("**{} AGO**", fmt_thousands(status.balance)),
        true,
    );
    if let Some(total) = status.total_assets {
        embed = embed.field("総資産", format!("**{} AGO**", fmt_thousands(total)), true);
    }
    if let Some(rate) = status.rate {
        embed = embed.field(
            TOKEN_NAME,
            format!(
                "**{}**（レート {} AGO）",
                fmt_tokens(status.tokens),
                fmt_tokens(rate)
            ),
            true,
        );
    }
    {
        let mut sub = format!("宝箱 {} 個", status.boxes);
        if !status.effects.is_empty() {
            sub.push_str(&format!("／効果発動中 {} 件", status.effects.len()));
        }
        embed = embed.field(
            "アイテム",
            format!(
                "全 **{} 個**（{} 種）／{}",
                status.items_total, status.items_kinds, sub
            ),
            true,
        );
    }
    {
        let (value, mut sub) = if status.machines > 0 {
            let mut sub = format!("受け取り待ち {} サイクル分", status.pending_cycles);
            if let Some(min) = status.min_cycles_left {
                sub.push_str(&format!("／最短の残り寿命 {min} サイクル"));
            }
            if status.commissions_total > 0 {
                sub.push_str(&format!(
                    "／委託 {} 件（受け取り可能 {} 件）",
                    status.commissions_total, status.commissions_ready
                ));
            }
            (format!("{} 台", status.machines), sub)
        } else {
            ("加工機なし".to_string(), String::new())
        };
        if status.streak_days > 0 {
            if !sub.is_empty() {
                sub.push('／');
            }
            sub.push_str(&format!(
                "ストリーク {} 日（生産ボーナスあり）",
                status.streak_days
            ));
        }
        let text = if sub.is_empty() {
            value
        } else {
            format!("{value}／{sub}")
        };
        embed = embed.field("工房", text, false);
    }
    if let Some(kind) = status.session_kind {
        let label = match kind {
            "slot" => "スロット",
            "double" => "ダブルアップ",
            "blackjack" => "ブラックジャック",
            other => other,
        };
        embed = embed.field("ギャンブル", format!("{label} のセッション進行中"), true);
    }
    if !status.effects.is_empty() {
        let lines: Vec<String> = status
            .effects
            .iter()
            .map(|(name, remaining)| format!("・{name}（あと{}）", format_remaining(*remaining)))
            .collect();
        embed = embed.field("発動中の効果", lines.join("\n"), false);
    }
    embed
}

/// バナー文の先頭絵文字を落とす（Python 版 _BANNER_EMOJI_RE 相当。
/// 画像内ではカラー絵文字が豆腐化するため文字情報だけを残す）。
fn strip_banner_emoji(text: &str) -> String {
    let stripped: String = text
        .chars()
        .skip_while(|c| {
            let cp = *c as u32;
            cp >= 0x1F000 || (0x2600..=0x27BF).contains(&cp) || cp == 0xFE0F
        })
        .collect();
    stripped.trim_start().to_string()
}

/// ステータスカード画像の (hero, banner, sections) を組み立てる
/// （Python 版 status_panel_content 相当。行の値・並びは原本どおり）。
pub fn status_panel_content(
    status: &MoneyStatus,
    user_id: Option<u64>,
    name: &str,
) -> (PanelHero, String, Vec<PanelSection>) {
    let banner = next_step_line(status)
        .map(|line| strip_banner_emoji(&line))
        .unwrap_or_default();
    let mut hero = PanelHero::new(
        "AGOコイン",
        format!("{} AGO", fmt_thousands(status.balance)),
    );
    if let Some(total) = status.total_assets {
        hero = hero.with_sub(format!("総資産 {} AGO", fmt_thousands(total)));
    }
    if let Some(uid) = user_id {
        hero = hero.with_user(uid, name);
    }
    let mut rows: Vec<PanelRow> = Vec::new();
    if let Some(rate) = status.rate {
        rows.push(
            PanelRow::new(TOKEN_NAME, fmt_tokens(status.tokens))
                .with_sub(format!("レート {} AGO", fmt_tokens(rate))),
        );
    }
    {
        let mut sub = format!("宝箱 {} 個", status.boxes);
        if !status.effects.is_empty() {
            sub.push_str(&format!("／効果発動中 {} 件", status.effects.len()));
        }
        rows.push(
            PanelRow::new(
                "アイテム",
                format!("全 {} 個（{} 種）", status.items_total, status.items_kinds),
            )
            .with_sub(sub),
        );
    }
    {
        let (value, mut sub) = if status.machines > 0 {
            let mut sub = format!("受け取り待ち {} サイクル分", status.pending_cycles);
            if let Some(min) = status.min_cycles_left {
                sub.push_str(&format!("／最短の残り寿命 {min} サイクル"));
            }
            if status.commissions_total > 0 {
                sub.push_str(&format!(
                    "／委託 {} 件（受け取り可能 {} 件）",
                    status.commissions_total, status.commissions_ready
                ));
            }
            (format!("{} 台", status.machines), sub)
        } else {
            ("加工機なし".to_string(), String::new())
        };
        if status.streak_days > 0 {
            if !sub.is_empty() {
                sub.push('／');
            }
            sub.push_str(&format!(
                "ストリーク {} 日（生産ボーナスあり）",
                status.streak_days
            ));
        }
        rows.push(PanelRow::new("工房", value).with_sub(sub));
    }
    if let Some(pool) = status.lottery_pool {
        rows.push(
            PanelRow::new("宝くじ", format!("プール {} AGO", fmt_thousands(pool))).with_sub(
                format!(
                    "自分のチケット {} 枚（締切 {}）",
                    status.lottery_tickets, status.lottery_closes
                ),
            ),
        );
    }
    if let Some(session_left) = status.mining_session_left {
        let state = if session_left > 0 {
            format!("掘れます（セッション残り {session_left} 回）")
        } else if status.mining_ready {
            "いま掘れます".to_string()
        } else {
            format!("次まで {}", format_remaining(status.mining_remaining))
        };
        rows.push(
            PanelRow::new("採掘", state)
                .with_sub(format!("プール {} AGO", fmt_thousands(status.mining_pool))),
        );
    }
    if let Some(kind) = status.session_kind {
        let label = match kind {
            "slot" => "スロット",
            "double" => "ダブルアップ",
            "blackjack" => "ブラックジャック",
            other => other,
        };
        rows.push(PanelRow::new(
            "ギャンブル",
            format!("{label} のセッション進行中"),
        ));
    }
    if let Some(count) = status.party_count {
        rows.push(PanelRow::new("編成", format!("{count} 体")));
    }
    let mut sections = vec![PanelSection::new(None, rows)];
    if !status.effects.is_empty() {
        let effect_rows: Vec<PanelRow> = status
            .effects
            .iter()
            .map(|(name, remaining)| {
                PanelRow::new(
                    name.clone(),
                    format!("あと{}", format_remaining(*remaining)),
                )
            })
            .collect();
        sections.push(PanelSection::new(
            Some("発動中の効果".to_string()),
            effect_rows,
        ));
    }
    (hero, banner, sections)
}

/// ステータス PNG を描く（Python 版 status_panel_png 相当）。
pub fn render_status_panel(
    font: &TextFont,
    status: &MoneyStatus,
    user_id: Option<u64>,
    name: &str,
    avatars: &std::collections::HashMap<u64, Option<Vec<u8>>>,
) -> Vec<u8> {
    let (hero, banner, sections) = status_panel_content(status, user_id, name);
    render_panel_png(
        font,
        "マネーパネル",
        &sections,
        MONEY_ACCENT,
        "",
        &banner,
        Some(&hero),
        avatars,
        "",
        "money-status",
    )
}

/// 画像参照だけを持つ Embed（Python 版 status_embed(image=True)）。
pub fn status_embed_image() -> CreateEmbed {
    CreateEmbed::new()
        .title("マネーパネル")
        .colour(0xF39C12)
        .image(format!("attachment://{STATUS_FILENAME}"))
}

/// 表示名とアバター画像を解決する（leaderboard_image.fetch_avatar_bytes
/// 相当）。shared::leaderboard::fetch_avatar_bytes は serenity の
/// キャッシュ参照（NotSend）を await 跨ぎで保持してしまい poise
/// コマンドの Send フューチャから呼べないため、exp.rs と同じく
/// キャッシュからは文字列だけを取り出す同等実装を持つ。失敗は
/// 空名／None（=プレースホルダ表示）。
async fn fetch_status_identity(
    http: &serenity::Context,
    owner: u64,
) -> (String, std::collections::HashMap<u64, Option<Vec<u8>>>) {
    use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
    let id = serenity::UserId::new(owner);
    // キャッシュ参照はこの文の中だけで使い、文字列化して落とす。
    let cached = http
        .cache
        .user(id)
        .map(|user| (user.name.clone(), user.face()));
    let (name, url) = match cached {
        Some(pair) => (pair.0, Some(pair.1)),
        None => match id.to_user(http).await.ok() {
            Some(user) => (user.name.clone(), Some(user.face())),
            None => (String::new(), None),
        },
    };
    let mut data = None;
    if let Some(url) = url {
        let transport = ReqwestTransport;
        let request = HttpRequest::get(url).timeout(Duration::from_secs(10));
        if let Ok(response) = transport.request(request).await {
            if response.status == 200 && !response.body.is_empty() {
                data = Some(response.body);
            }
        }
    }
    let mut avatars = std::collections::HashMap::new();
    avatars.insert(owner, data);
    (name, avatars)
}

/// パネルの (Embed, 添付, ステータス) を返す。PNG が生成できれば
/// 画像版 Embed＋添付、できなければ従来のテキスト Embed。
/// アバターと表示名は http 経由で解決する（失敗時はプレースホルダ）。
async fn status_message_parts(
    http: &serenity::Context,
    data: &Data,
    owner: u64,
) -> (CreateEmbed, Option<CreateAttachment>, MoneyStatus) {
    let status = collect_status(data, owner);
    let Some(font) = load_board_font() else {
        return (status_embed(&status), None, status);
    };
    let (name, avatars) = fetch_status_identity(http, owner).await;
    let png = render_status_panel(&font, &status, Some(owner), &name, &avatars);
    (
        status_embed_image(),
        Some(CreateAttachment::bytes(png, STATUS_FILENAME.to_string())),
        status,
    )
}

struct PanelButton {
    value: &'static str,
    label: &'static str,
    style: ButtonStyle,
}

fn buttons_for(category: &str, status: &MoneyStatus) -> Vec<PanelButton> {
    let b = |value, label, style| PanelButton {
        value,
        label,
        style,
    };
    let mut buttons = match category {
        "market" => vec![
            b("token_buy", "買う", ButtonStyle::Success),
            b("token_sell", "売る", ButtonStyle::Danger),
            b("market", "市場パネル", ButtonStyle::Primary),
        ],
        "items" => vec![
            b("item_buy", "買う", ButtonStyle::Success),
            b("item_sell", "売る", ButtonStyle::Primary),
            b("item_use", "使う", ButtonStyle::Primary),
            b("open_boxes", "宝箱を開ける", ButtonStyle::Danger),
            b("items", "アイテムパネル", ButtonStyle::Secondary),
            b("role_shop", "ロールショップ", ButtonStyle::Secondary),
        ],
        "craft" => vec![
            b("craft", "合成する", ButtonStyle::Success),
            b("claim_production", "生産物を受け取る", ButtonStyle::Primary),
            b("claim_commissions", "委託を受け取る", ButtonStyle::Primary),
            b("machine_buy", "加工機を買う", ButtonStyle::Success),
            b("workshop", "工房パネル", ButtonStyle::Secondary),
        ],
        "play" => vec![
            b("dig", "採掘する", ButtonStyle::Success),
            b("lottery_buy", "宝くじを買う", ButtonStyle::Primary),
            b("lottery", "宝くじパネル", ButtonStyle::Secondary),
            b("steal", "盗む", ButtonStyle::Danger),
            b("slot", "スロット", ButtonStyle::Primary),
            b("double", "ダブルアップ", ButtonStyle::Primary),
            b("blackjack", "ブラックジャック", ButtonStyle::Primary),
            b("bj_duel", "ブラックジャック対決", ButtonStyle::Primary),
            b("dice", "ダイスベット", ButtonStyle::Primary),
            b("gacha", "ガチャ", ButtonStyle::Primary),
        ],
        "more" => vec![
            b("pay", "送金", ButtonStyle::Primary),
            b("status", "プレイヤー状況", ButtonStyle::Secondary),
            b(
                "coin_leaderboard",
                "コイン保有ランキング",
                ButtonStyle::Secondary,
            ),
            b("daily_report", "日報DMを設定", ButtonStyle::Secondary),
            b("clan", "クラン", ButtonStyle::Secondary),
        ],
        _ => vec![
            b("dig", "採掘する", ButtonStyle::Success),
            b("claim_production", "生産物を受け取る", ButtonStyle::Primary),
            b("claim_commissions", "委託を受け取る", ButtonStyle::Primary),
            b("open_boxes", "宝箱を開ける", ButtonStyle::Danger),
        ],
    };
    if category == "home" {
        if status.starter_claimed == Some(false) {
            buttons.push(b(
                "claim_starter",
                "スターターを受け取る",
                ButtonStyle::Success,
            ));
        }
        if status.daily_claimed == Some(false) {
            buttons.push(b(
                "claim_daily",
                "今日のボーナスを受け取る",
                ButtonStyle::Success,
            ));
        }
        if status.prison_remaining.is_some() {
            buttons.push(b("jailbreak", "脱獄を試みる", ButtonStyle::Danger));
        }
    }
    buttons
}

fn panel_components(category: &str, status: &MoneyStatus) -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = CATEGORIES
        .iter()
        .map(|(value, label)| {
            CreateSelectMenuOption::new(*label, *value).default_selection(*value == category)
        })
        .collect();
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new("money:category", CreateSelectMenuKind::String { options })
            .placeholder("カテゴリを選択してください"),
    )];
    for chunk in buttons_for(category, status).chunks(5) {
        rows.push(CreateActionRow::Buttons(
            chunk
                .iter()
                .map(|button| {
                    CreateButton::new(format!("money:{}", button.value))
                        .label(button.label)
                        .style(button.style)
                })
                .collect(),
        ));
    }
    rows
}

async fn refresh_panel(
    http: &serenity::Context,
    data: &Data,
    message: &Message,
    owner: u64,
    category: &str,
) {
    let (embed, attachment, status) = status_message_parts(http, data, owner).await;
    let payload = crate::shared::cv2::panel_edit_data(&embed, &panel_components(category, &status));
    match attachment {
        Some(file) => {
            let _ = crate::shared::cv2::edit_message_with_files(
                &http.http,
                message.channel_id,
                message.id,
                &payload,
                vec![file],
            )
            .await;
        }
        None => {
            let _ = crate::shared::cv2::edit_message(
                &http.http,
                message.channel_id,
                message.id,
                &payload,
            )
            .await;
        }
    }
}

/// マネーパネルを進行する（Python 版 MoneyPanelView）。
pub async fn drive_panel(
    http: &serenity::Context,
    data: &Data,
    message: Message,
    owner: u64,
    mut category: String,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    let channel_id = message.channel_id;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        let custom_id = interaction.data.custom_id.clone();
        if custom_id == "money:category" {
            if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                &interaction.data.kind
            {
                if let Some(value) = values.first() {
                    if CATEGORIES.iter().any(|(key, _)| key == value) {
                        category = value.clone();
                    }
                }
            }
            let (embed, attachment, status) = status_message_parts(http, data, owner).await;
            let payload =
                crate::shared::cv2::panel_edit_data(&embed, &panel_components(&category, &status));
            match attachment {
                Some(file) => {
                    crate::shared::cv2::respond_update_with_files(
                        &http.http,
                        &interaction,
                        &payload,
                        vec![file],
                    )
                    .await?;
                }
                None => {
                    crate::shared::cv2::respond_update(&http.http, &interaction, &payload).await?;
                }
            }
            continue;
        }
        let Some(action) = custom_id.strip_prefix("money:") else {
            continue;
        };
        match action {
            // ---- その場で完結する直接実行 ----
            "claim_starter" | "claim_daily" | "open_boxes" | "claim_production"
            | "claim_commissions" | "jailbreak" => {
                let ephemeral = action == "jailbreak";
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(
                            CreateInteractionResponseMessage::new().ephemeral(ephemeral),
                        ),
                    )
                    .await?;
                let text = match action {
                    "claim_starter" => claim_starter(data, owner),
                    "claim_daily" => claim_daily_bonus(data, owner),
                    "open_boxes" => items::execute_open_boxes(data, owner),
                    "claim_production" => workshop::execute_claim(data, owner),
                    "claim_commissions" => workshop::execute_claim_commissions(data, owner),
                    _ => hub::jailbreak_message(data, owner),
                };
                if ephemeral {
                    followup_text_ephemeral(http, &interaction, &text).await?;
                } else {
                    followup_text(http, &interaction, &text).await?;
                }
                refresh_panel(http, data, &message, owner, &category).await;
            }
            // ---- ランキング・日報（バッチ BI で general パネルと共用） ----
            "coin_leaderboard" => {
                let embed = super::panel::coin_leaderboard_embed(http, data).await;
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .embed(embed)
                                .ephemeral(true),
                        ),
                    )
                    .await?;
            }
            "daily_report" => {
                let enabled = crate::features::support::runtime::toggle_daily_report(data, owner);
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content(super::panel::daily_report_message(enabled))
                                .ephemeral(true),
                        ),
                    )
                    .await?;
            }
            // ---- モーダル／セレクト系の dispatch ----
            "item_sell" => {
                items::run_sell_modal(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                )
                .await?;
            }
            "pay" => {
                pay::open_pay_modal(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                )
                .await?;
            }
            "token_buy" | "token_sell" => {
                market::run_trade_modal(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    action == "token_buy",
                )
                .await?;
            }
            "item_buy" | "item_use" => {
                items::run_pick_flow(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    if action == "item_buy" { "buy" } else { "use" },
                )
                .await?;
            }
            "lottery_buy" => {
                lottery::open_buy_panel(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    owner,
                )
                .await?;
            }
            "machine_buy" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                workshop::drive_buy_machine(http, data, channel_id, owner).await?;
            }
            "craft" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let owned = workshop::craftable_inventory(data, owner, now_secs());
                let (embed, png) = workshop::craft_embed_with_image(data, owner, now_secs(), false);
                let mut message = CreateMessage::new()
                    .embed(embed)
                    .components(workshop::craft_components(&owned));
                if let Some(bytes) = png {
                    message = message.add_file(serenity::CreateAttachment::bytes(
                        bytes,
                        workshop::CRAFT_FILENAME,
                    ));
                }
                if let Ok(sub) = channel_id.send_message(http, message).await {
                    workshop::drive_craft_panel(http, data, sub, owner, false).await?;
                }
            }
            // ---- 別パネルを開く dispatch ----
            "market" | "items" | "workshop" | "steal" | "dig" | "lottery" | "gacha" | "clan" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                match action {
                    "market" => {
                        let (embed, attachment) = market::market_message_parts(data, owner);
                        let mut message = CreateMessage::new()
                            .embed(embed)
                            .components(market::market_components());
                        if let Some(attachment) = attachment {
                            message = message.add_file(attachment);
                        }
                        if let Ok(sub) = channel_id.send_message(http, message).await {
                            market::drive_market_panel(http, data, sub, owner).await?;
                        }
                    }
                    "items" => {
                        let (embed, attachment) =
                            items::items_embed_with_image(&data.items, owner, now_secs());
                        let mut message = CreateMessage::new()
                            .embed(embed)
                            .components(items::items_components());
                        if let Some(file) = attachment {
                            message = message.add_file(file);
                        }
                        if let Ok(sub) = channel_id.send_message(http, message).await {
                            items::drive_items_panel(http, data, sub, owner).await?;
                        }
                    }
                    "workshop" => {
                        let (embed, png) =
                            workshop::workshop_embed_with_image(data, owner, now_secs());
                        let mut message = CreateMessage::new()
                            .embed(embed)
                            .components(workshop::workshop_components());
                        if let Some(bytes) = png {
                            message = message.add_file(serenity::CreateAttachment::bytes(
                                bytes,
                                workshop::WORKSHOP_FILENAME,
                            ));
                        }
                        if let Ok(sub) = channel_id.send_message(http, message).await {
                            workshop::drive_workshop_panel(http, data, sub, owner).await?;
                        }
                    }
                    "dig" => {
                        if let Ok(sub) = channel_id
                            .send_message(
                                http,
                                CreateMessage::new()
                                    .embed(mining::mining_embed(data, owner, None))
                                    .components(mining::mining_components()),
                            )
                            .await
                        {
                            mining::drive_mining_panel(http, data, sub, owner).await?;
                        }
                    }
                    "lottery" => {
                        lottery::settle_lottery(data);
                        let (embed, attachment) = lottery::lottery_message_parts(http, data, owner);
                        let mut message = CreateMessage::new()
                            .embed(embed)
                            .components(lottery::lottery_components());
                        if let Some(attachment) = attachment {
                            message = message.add_file(attachment);
                        }
                        if let Ok(sub) = channel_id.send_message(http, message).await {
                            lottery::drive_lottery_panel(http, data, sub, owner).await?;
                        }
                    }
                    "gacha" => {
                        if let Ok(sub) = channel_id
                            .send_message(
                                http,
                                CreateMessage::new()
                                    .embed(gacha::summary_embed(data, owner))
                                    .components(gacha::gacha_components()),
                            )
                            .await
                        {
                            gacha::drive_gacha_panel(http, data, sub, owner).await?;
                        }
                    }
                    "clan" => {
                        if let Ok(sub) = channel_id
                            .send_message(
                                http,
                                CreateMessage::new()
                                    .embed(clan::clan_embed(data, owner))
                                    .components(clan::clan_components(data, owner)),
                            )
                            .await
                        {
                            clan::drive_clan_panel(http, data, sub, owner).await?;
                        }
                    }
                    _ => {
                        if let Ok(sub) = channel_id
                            .send_message(
                                http,
                                CreateMessage::new()
                                    .embed(circulation::steal_embed(data, owner))
                                    .components(circulation::steal_components()),
                            )
                            .await
                        {
                            circulation::drive_steal_panel(
                                http,
                                data,
                                sub,
                                owner,
                                message.guild_id,
                            )
                            .await?;
                        }
                    }
                }
            }
            // ---- 他機能への dispatch（Python 版 _dispatch 委譲） ----
            "role_shop" => {
                role_shop::open_panel(
                    http,
                    data,
                    &crate::features::action_source::ActionSource::Component(&interaction),
                    owner,
                )
                .await?;
            }
            "status" => {
                let status = collect_status(data, owner);
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .embed(status_embed(&status))
                                .ephemeral(true),
                        ),
                    )
                    .await?;
            }
            "slot" | "double" | "blackjack" | "dice" | "bj_duel" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                crate::features::game::gambling::open_from_panel(
                    http, data, channel_id, owner, action,
                )
                .await?;
            }
            // ---- 未配線 ----
            _ => {
                respond_ephemeral(http, &interaction, UNAVAILABLE).await?;
            }
        }
    }
}

/// /general dispatch からカテゴリ指定でマネーパネルを開く入口。
pub async fn open_panel(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    category: &str,
) -> Result<(), Error> {
    let owner = source.user_id();
    source.defer(http).await?;
    let (embed, attachment, status) = status_message_parts(http, data, owner).await;
    let payload = crate::shared::cv2::panel_data(&embed, &panel_components(category, &status));
    let sub = match attachment {
        Some(file) => {
            crate::shared::cv2::send_message_with_files(
                &http.http,
                source.channel_id(),
                &payload,
                vec![file],
            )
            .await?
        }
        None => crate::shared::cv2::send_message(&http.http, source.channel_id(), &payload).await?,
    };
    drive_panel(http, data, sub, owner, category.to_string()).await
}

/// /money: マネーパネルを開く（Python 版では /general のマネージャンルから開く）。
#[poise::command(slash_command)]
pub async fn money(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let http = ctx.serenity_context();
    let (embed, attachment, status) = status_message_parts(http, data, owner).await;
    let prison_note = status.prison_remaining.map(|remaining| {
        format!(
            "🚔 **逮捕中**（釈放まであと{}）。マネー系の操作はできません。",
            format_remaining(remaining)
        )
    });
    let files: Vec<CreateAttachment> = attachment.into_iter().collect();
    let message = crate::features::panel_v2::send_panel_initial_with_files(
        ctx,
        embed,
        panel_components("home", &status),
        false,
        files,
    )
    .await?;
    if let Some(note) = prison_note {
        let _ = ctx
            .send(CreateReply::default().content(note).ephemeral(true))
            .await;
    }
    drive_panel(http, data, message, owner, "home".to_string()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn claim_stores_roundtrip() {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("agobot-money-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let starter = dir.join("starter.json");
        let daily = dir.join("daily.json");
        let mut stores =
            ClaimStores::load_from(starter.clone(), daily.clone(), StdRng::seed_from_u64(5));
        assert!(!stores.starter_claimed(42));
        assert!(stores.try_claim_starter(42));
        assert!(!stores.try_claim_starter(42));
        assert!(stores.try_claim_daily(42, "2026-12-04"));
        assert!(!stores.try_claim_daily(42, "2026-12-04"));
        assert!(stores.try_claim_daily(42, "2026-12-05"));
        let reloaded = ClaimStores::load_from(starter, daily, StdRng::seed_from_u64(5));
        assert!(reloaded.starter_claimed(42));
        assert!(reloaded.daily_claimed(42, "2026-12-05"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn home_buttons_follow_claim_state() {
        let status = MoneyStatus {
            balance: 500,
            rate: None,
            tokens: 0.0,
            total_assets: None,
            items_total: 0,
            items_kinds: 0,
            boxes: 0,
            effects: Vec::new(),
            machines: 0,
            pending_cycles: 0,
            min_cycles_left: None,
            commissions_total: 0,
            commissions_ready: 0,
            streak_days: 0,
            workshop_ready: false,
            session_kind: None,
            prison_remaining: Some(600.0),
            starter_claimed: Some(false),
            daily_claimed: Some(false),
            lottery_pool: Some(5_000),
            lottery_tickets: 2,
            lottery_closes: "12/05 21:00".to_string(),
            mining_session_left: Some(0),
            mining_ready: true,
            mining_remaining: 0.0,
            mining_pool: 3_000,
            party_count: Some(3),
        };
        let values: Vec<&str> = buttons_for("home", &status)
            .iter()
            .map(|button| button.value)
            .collect();
        assert!(values.contains(&"claim_starter"));
        assert!(values.contains(&"claim_daily"));
        assert!(values.contains(&"jailbreak"));
        assert!(next_step_line(&status).is_none());
    }

    #[test]
    fn status_panel_content_matches_python_rows() {
        let status = MoneyStatus {
            balance: 1_500,
            rate: Some(100.0),
            tokens: 2.5,
            total_assets: Some(1_750),
            items_total: 4,
            items_kinds: 2,
            boxes: 1,
            effects: vec![("採掘ブースト".to_string(), 600.0)],
            machines: 1,
            pending_cycles: 2,
            min_cycles_left: Some(3),
            commissions_total: 0,
            commissions_ready: 0,
            streak_days: 0,
            workshop_ready: false,
            session_kind: None,
            prison_remaining: None,
            starter_claimed: Some(true),
            daily_claimed: Some(true),
            lottery_pool: Some(5_000),
            lottery_tickets: 2,
            lottery_closes: "12/05 21:00".to_string(),
            mining_session_left: Some(0),
            mining_ready: true,
            mining_remaining: 0.0,
            mining_pool: 3_000,
            party_count: Some(3),
        };
        let (hero, banner, sections) = status_panel_content(&status, Some(42), "名前");
        assert_eq!(hero.value, "1,500 AGO");
        assert_eq!(hero.sub, "総資産 1,750 AGO");
        assert_eq!(hero.user_id, Some(42));
        assert!(banner.is_empty());
        let labels: Vec<&str> = sections[0]
            .rows
            .iter()
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(
            labels,
            vec![TOKEN_NAME, "アイテム", "工房", "宝くじ", "採掘", "編成"]
        );
        assert_eq!(sections[0].rows[0].value, "2.50");
        assert_eq!(sections[0].rows[0].sub, "レート 100.00 AGO");
        assert_eq!(
            sections[0].rows[3].sub,
            "自分のチケット 2 枚（締切 12/05 21:00）"
        );
        assert_eq!(sections[0].rows[4].value, "いま掘れます");
        assert_eq!(sections[1].title.as_deref(), Some("発動中の効果"));
        assert_eq!(sections[1].rows[0].label, "採掘ブースト");
        assert!(sections[1].rows[0].value.starts_with("あと"));
        // バナーの絵文字落とし。
        assert_eq!(
            strip_banner_emoji("🏭 工房で受け取りができます。"),
            "工房で受け取りができます。"
        );
        assert_eq!(
            strip_banner_emoji("まずは採掘と宝くじから始めてみてください。"),
            "まずは採掘と宝くじから始めてみてください。"
        );
    }

    #[test]
    fn status_panel_png_smoke() {
        let Some(font) = load_board_font() else {
            return;
        };
        let status = MoneyStatus {
            balance: 500,
            rate: None,
            tokens: 0.0,
            total_assets: None,
            items_total: 0,
            items_kinds: 0,
            boxes: 0,
            effects: Vec::new(),
            machines: 0,
            pending_cycles: 0,
            min_cycles_left: None,
            commissions_total: 0,
            commissions_ready: 0,
            streak_days: 0,
            workshop_ready: false,
            session_kind: None,
            prison_remaining: None,
            starter_claimed: Some(true),
            daily_claimed: Some(true),
            lottery_pool: None,
            lottery_tickets: 0,
            lottery_closes: String::new(),
            mining_session_left: None,
            mining_ready: false,
            mining_remaining: 0.0,
            mining_pool: 0,
            party_count: None,
        };
        let png = render_status_panel(
            &font,
            &status,
            Some(42),
            "名前",
            &std::collections::HashMap::new(),
        );
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), 1000);
    }
}
