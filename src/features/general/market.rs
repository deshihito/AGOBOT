//! マーケット配線（原本: src/bot/features/market.py + market/cog.py）。
//!
//! MarketState は logic 側の型をそのまま保持し、ファイル形式は Python 版の
//! market.json と互換（history の時刻は ISO 8601 文字列で保存する）。
//! 手数料の消却分は economy pool（GamblingFeature が保持する共有プール）へ
//! 還流する（Python 版の共有 economy_store と等価）。
//! パネルは /general の general:market の代替として /market で開く。
//!
//! TODO: チャート画像（matplotlib）は未移植のためパネルはテキスト表示のみ。
//! TODO: WorldBox 橋渡し（buy_structured 等）と取引履歴の記録は DB 依存のため未配線。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, InputTextStyle,
    Message,
};

use super::econ::{
    disable_components, epoch_from_iso, iso_from_epoch, now_secs, wait_owner_action,
};
use crate::features::game::lobby::prompt_modal;
use crate::features::game::prison_block;
use crate::features::game::wallet::LocalWallet;
use crate::features::{Context, Data, Error};
use crate::logic::general::circulation::jst_date_string;
use crate::logic::general::economy_helpers::fmt_tokens;
use crate::logic::general::items::{
    FEE_DISCOUNT_EFFECT, FEE_DISCOUNT_MULTIPLIER, TRADE_VIP_CAP_RATIO, TRADE_VIP_EFFECT,
};
use crate::logic::general::market::{
    HistoryEntry, MarketState, FEE_RATE, HISTORY_KEEP, RATE_MAX, RATE_MIN, TICK_SECONDS,
    TOKEN_NAME, TOTAL_TOKEN_SUPPLY,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::logic::support::emojis::SUCCESS;
use crate::logic::support::messages::{
    market_trade_failed, COIN_UPDATE_FAILED_RETRY, MARKET_INVALID_AMOUNT,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);

/// マーケット機能の状態。
pub struct MarketFeature {
    file: JsonStore,
    pub state: MarketState,
    started_at: String,
    rng: StdRng,
}

fn num_f64(value: Option<&Json>, default: f64) -> f64 {
    match value {
        Some(Json::Int(v)) => *v as f64,
        Some(Json::Num(v)) => *v,
        _ => default,
    }
}

fn num_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => *v as i64,
        _ => 0,
    }
}

fn str_field<'a>(value: Option<&'a Json>, default: &'a str) -> &'a str {
    match value {
        Some(Json::Str(s)) => s.as_str(),
        _ => default,
    }
}

impl MarketFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("MARKET_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/market.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut state = MarketState::new(&jst_date_string(now_secs() as f64));
        let mut started_at = String::new();
        if let Json::Obj(root) = file.state() {
            let get = |key: &str| root.iter().find(|(k, _)| k == key).map(|(_, v)| v);
            state.rate = num_f64(get("rate"), state.rate);
            state.trend = num_f64(get("trend"), state.trend);
            state.day_open_rate = num_f64(get("day_open_rate"), state.day_open_rate);
            state.net_flow_aga = num_f64(get("net_flow_aga"), state.net_flow_aga);
            state.pool_aga = num_i64(get("pool_aga"));
            state.pool_token = num_f64(get("pool_token"), state.pool_token);
            state.burned_aga = num_i64(get("burned_aga"));
            state.day_key = str_field(get("day_key"), "").to_string();
            state.last_news = str_field(get("last_news"), "").to_string();
            state.halt_reason = str_field(get("halt_reason"), "").to_string();
            state.halt_until = match get("halt_until") {
                Some(Json::Str(s)) if !s.is_empty() => epoch_from_iso(s).map(|v| v as i64),
                _ => None,
            };
            started_at = str_field(get("started_at"), "").to_string();
            if let Some(Json::Obj(entries)) = get("balances") {
                for (uid, value) in entries {
                    let amount = num_f64(Some(value), 0.0);
                    if amount > 0.0 {
                        state.balances.insert(uid.clone(), amount);
                    }
                }
            }
            if let Some(Json::Arr(entries)) = get("history") {
                let mut history = Vec::new();
                for entry in entries {
                    let Json::Obj(obj) = entry else { continue };
                    let get_e = |key: &str| obj.iter().find(|(k, _)| k == key).map(|(_, v)| v);
                    let rate = match get_e("rate") {
                        Some(Json::Int(v)) => *v as f64,
                        Some(Json::Num(v)) => *v,
                        _ => continue,
                    };
                    let t = match get_e("t") {
                        Some(Json::Str(s)) => epoch_from_iso(s).map(|v| v as i64).unwrap_or(0),
                        Some(Json::Int(v)) => *v,
                        _ => 0,
                    };
                    let volume = num_f64(get_e("volume"), 0.0);
                    history.push(HistoryEntry { t, rate, volume });
                }
                if history.len() > HISTORY_KEEP {
                    history.drain(..history.len() - HISTORY_KEEP);
                }
                state.history = history;
            }
        }
        // 保存則の補正（Python 版 _clean_state）。
        let held: f64 = state.balances.values().sum();
        if (state.pool_token + held - TOTAL_TOKEN_SUPPLY).abs() > 0.01 {
            state.pool_token = (TOTAL_TOKEN_SUPPLY - held).max(0.0);
        }
        state.rate = state.rate.clamp(RATE_MIN, RATE_MAX);
        Self {
            file,
            state,
            started_at,
            rng,
        }
    }

    fn sync(&mut self) {
        let state = &self.state;
        let balances: Vec<(String, Json)> = state
            .balances
            .iter()
            .map(|(uid, amount)| (uid.clone(), Json::Num(*amount)))
            .collect();
        let history: Vec<Json> = state
            .history
            .iter()
            .map(|entry| {
                Json::Obj(vec![
                    ("t".to_string(), Json::Str(iso_from_epoch(entry.t as f64))),
                    ("rate".to_string(), Json::Num(entry.rate)),
                    ("volume".to_string(), Json::Num(entry.volume)),
                ])
            })
            .collect();
        let root = Json::Obj(vec![
            ("rate".to_string(), Json::Num(state.rate)),
            ("trend".to_string(), Json::Num(state.trend)),
            ("day_open_rate".to_string(), Json::Num(state.day_open_rate)),
            ("net_flow_aga".to_string(), Json::Num(state.net_flow_aga)),
            ("pool_aga".to_string(), Json::Int(state.pool_aga)),
            ("pool_token".to_string(), Json::Num(state.pool_token)),
            ("burned_aga".to_string(), Json::Int(state.burned_aga)),
            ("day_key".to_string(), Json::Str(state.day_key.clone())),
            ("last_news".to_string(), Json::Str(state.last_news.clone())),
            (
                "halt_reason".to_string(),
                Json::Str(state.halt_reason.clone()),
            ),
            (
                "halt_until".to_string(),
                match state.halt_until {
                    Some(epoch) => Json::Str(iso_from_epoch(epoch as f64)),
                    None => Json::Null,
                },
            ),
            ("started_at".to_string(), Json::Str(self.started_at.clone())),
            ("balances".to_string(), Json::Obj(balances)),
            ("history".to_string(), Json::Arr(history)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    /// 価格 tick（Python 版 _tick 相当）。ニュースが出たらその文を返す。
    pub fn tick(&mut self, now: i64) -> Option<String> {
        let before = self.state.last_news.clone();
        self.state
            .tick(&mut self.rng, now, &jst_date_string(now as f64));
        self.sync();
        if !self.state.last_news.is_empty() && self.state.last_news != before {
            Some(self.state.last_news.clone())
        } else {
            None
        }
    }

    pub fn rate(&self) -> f64 {
        self.state.rate
    }

    pub fn token_balance(&self, user_id: u64) -> f64 {
        self.state.token_balance(&user_id.to_string())
    }

    fn fee_rate(&self, data: &Data, user_id: u64) -> f64 {
        let mut items = data.items.lock().unwrap();
        if items.has_effect(&user_id.to_string(), FEE_DISCOUNT_EFFECT, now_secs()) {
            FEE_RATE * FEE_DISCOUNT_MULTIPLIER
        } else {
            FEE_RATE
        }
    }

    fn cap_ratio(&self, data: &Data, user_id: u64) -> Option<f64> {
        let mut items = data.items.lock().unwrap();
        if items.has_effect(&user_id.to_string(), TRADE_VIP_EFFECT, now_secs()) {
            Some(TRADE_VIP_CAP_RATIO)
        } else {
            None
        }
    }

    /// 買いの適用＋結果文（Python 版 cog.execute_buy）。
    pub fn apply_buy_and_report(&mut self, data: &Data, user_id: u64, aga_amount: i64) -> String {
        if let Some(blocked) = prison_block(data, user_id) {
            return market_trade_failed(&blocked);
        }
        let fee_rate = self.fee_rate(data, user_id);
        let cap_ratio = self.cap_ratio(data, user_id);
        let now = now_secs();
        if let Err(err) = self
            .state
            .validate_buy(aga_amount, now, Some(fee_rate), cap_ratio)
        {
            return market_trade_failed(&err.0);
        }
        let coin_balance = match data.wallet.change_balance(user_id, -aga_amount, true) {
            ChangeOutcome::Insufficient => {
                return market_trade_failed("コインが不足しています。");
            }
            ChangeOutcome::Failed => {
                return market_trade_failed(COIN_UPDATE_FAILED_RETRY);
            }
            ChangeOutcome::Updated(balance) => balance,
        };
        let uid = user_id.to_string();
        let result = match self.state.apply_buy(&uid, aga_amount, Some(fee_rate)) {
            Ok(result) => result,
            Err(err) => {
                let _ = data.wallet.change_balance(user_id, aga_amount, false);
                return market_trade_failed(&err.0);
            }
        };
        self.sync();
        if result.burned > 0 {
            data.gambling
                .lock()
                .unwrap()
                .recycle_external_loss(result.burned);
        }
        format!(
            "{SUCCESS} **{TOKEN_NAME}を買いました**\n{} AGO → **{} {TOKEN_NAME}**（レート {}、手数料 {} AGO）\n保有量: {} {TOKEN_NAME} / コイン残高: {} AGO",
            fmt_thousands(aga_amount),
            fmt_tokens(result.quote.tokens),
            fmt_tokens(result.quote.rate),
            fmt_thousands(result.quote.fee),
            fmt_tokens(result.balance),
            fmt_thousands(coin_balance),
        )
    }

    /// 売りの適用＋結果文（Python 版 cog.execute_sell）。
    pub fn apply_sell_and_report(
        &mut self,
        data: &Data,
        user_id: u64,
        token_amount: f64,
    ) -> String {
        if let Some(blocked) = prison_block(data, user_id) {
            return market_trade_failed(&blocked);
        }
        let fee_rate = self.fee_rate(data, user_id);
        let cap_ratio = self.cap_ratio(data, user_id);
        let now = now_secs();
        let uid = user_id.to_string();
        if let Err(err) =
            self.state
                .validate_sell(&uid, token_amount, now, Some(fee_rate), cap_ratio)
        {
            return market_trade_failed(&err.0);
        }
        let result = match self.state.apply_sell(&uid, token_amount, Some(fee_rate)) {
            Ok(result) => result,
            Err(err) => return market_trade_failed(&err.0),
        };
        self.sync();
        let coin_balance =
            match data
                .wallet
                .change_balance_with(user_id, result.quote.net_aga, false, Some(0))
            {
                ChangeOutcome::Updated(balance) => balance,
                _ => {
                    self.state.rollback_sell(&uid, token_amount, &result);
                    self.sync();
                    return market_trade_failed(COIN_UPDATE_FAILED_RETRY);
                }
            };
        if result.burned > 0 {
            data.gambling
                .lock()
                .unwrap()
                .recycle_external_loss(result.burned);
        }
        format!(
            "{SUCCESS} **{TOKEN_NAME}を売りました**\n{} {TOKEN_NAME} → **{} AGO**（レート {}、手数料 {} AGO）\n保有量: {} {TOKEN_NAME} / コイン残高: {} AGO",
            fmt_tokens(token_amount),
            fmt_thousands(result.quote.net_aga),
            fmt_tokens(result.quote.rate),
            fmt_thousands(result.quote.fee),
            fmt_tokens(result.balance),
            fmt_thousands(coin_balance),
        )
    }
}

/// 買い（ロック取得込み）。
pub fn execute_buy(data: &Data, user_id: u64, aga_amount: i64) -> String {
    let mut market = data.market.lock().unwrap();
    market.apply_buy_and_report(data, user_id, aga_amount)
}

/// 売り（ロック取得込み）。
pub fn execute_sell(data: &Data, user_id: u64, token_amount: f64) -> String {
    let mut market = data.market.lock().unwrap();
    market.apply_sell_and_report(data, user_id, token_amount)
}

/// tick ループを開始する（Python 版の tasks.loop 相当）。
pub fn spawn_tick(market: Arc<Mutex<MarketFeature>>) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(TICK_SECONDS as u64)).await;
            let mut guard = market.lock().unwrap();
            guard.tick(now_secs());
        }
    });
}

fn percent(change: f64) -> String {
    format!("{:+.2}%", change * 100.0)
}

/// 市場パネルの Embed（Python 版 _market_embed のテキスト版）。
/// halt_status が期限切れの停止を解除するため &mut で受ける。
pub fn market_embed(market: &mut MarketFeature, wallet: &LocalWallet, user_id: u64) -> CreateEmbed {
    let state = &mut market.state;
    let now = now_secs();
    let change_day = if state.day_open_rate != 0.0 {
        state.rate / state.day_open_rate - 1.0
    } else {
        0.0
    };
    let mut change_1h = 0.0;
    for entry in state.history.iter().rev() {
        if entry.t <= now - 3600 {
            if entry.rate != 0.0 {
                change_1h = state.rate / entry.rate - 1.0;
            }
            break;
        }
    }
    let balance = state.token_balance(&user_id.to_string());
    let coin = wallet.balance(user_id).unwrap_or(0);
    let mut description = format!(
        "現在レート: **{} AGO / {TOKEN_NAME}**\n直近1時間: {} / 本日: {}\nあなたの保有量: **{} {TOKEN_NAME}**（約 {} AGO）\nコイン残高: {} AGO\n1回の取引上限: {} AGO",
        fmt_tokens(state.rate),
        percent(change_1h),
        percent(change_day),
        fmt_tokens(balance),
        fmt_thousands((balance * state.rate) as i64),
        fmt_thousands(coin),
        fmt_thousands(state.trade_cap_aga(None)),
    );
    if !state.last_news.is_empty() {
        description.push_str(&format!("\n📰 {}", state.last_news));
    }
    let (halted, _) = state.halt_status(now);
    if halted {
        let remaining = state
            .halt_until
            .map(|until| (until - now).max(0))
            .unwrap_or(0);
        description.push_str(&format!(
            "\n⛔ 現在取引停止中です（残り約{}分）。",
            (remaining + 59) / 60
        ));
    }
    CreateEmbed::new()
        .title(format!("📈 {TOKEN_NAME} マーケット"))
        .description(description)
        .colour(0x2ECC71)
        .footer(serenity::CreateEmbedFooter::new(format!(
            "手数料 {}%（市場アイテムで半額）/ 上限は市場アイテムで拡大",
            (FEE_RATE * 100.0) as i64
        )))
}

pub fn market_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("market:refresh")
            .label("更新")
            .style(ButtonStyle::Secondary),
        CreateButton::new("market:buy")
            .label("買う")
            .style(ButtonStyle::Success),
        CreateButton::new("market:sell")
            .label("売る")
            .style(ButtonStyle::Danger),
    ])]
}

fn trade_modal(buying: bool) -> CreateModal {
    let (custom_id, title, label) = if buying {
        (
            "market:buy_modal",
            format!("{TOKEN_NAME}を買う"),
            "使う AGO（整数）".to_string(),
        )
    } else {
        (
            "market:sell_modal",
            format!("{TOKEN_NAME}を売る"),
            format!("売る {TOKEN_NAME} の量"),
        )
    };
    CreateModal::new(custom_id, title).components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Short, label, "amount").required(true),
    )])
}

/// 買う/売るモーダルを開いて取引する（パネルとマネーパネルの共通処理）。
pub async fn run_trade_modal(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    buying: bool,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let owner = interaction.user.id.get();
    let custom_id = if buying {
        "market:buy_modal"
    } else {
        "market:sell_modal"
    };
    let Some(submit) = prompt_modal(
        http,
        &shard,
        interaction,
        trade_modal(buying),
        custom_id,
        owner,
        PANEL_TIMEOUT,
    )
    .await
    else {
        return Ok(());
    };
    let raw = crate::features::support::modal_value(&submit, "amount").replace(',', "");
    let parsed: Option<f64> = raw.trim().parse().ok();
    let text = match parsed {
        Some(value) if value.is_finite() => {
            if buying {
                if value.fract() != 0.0 {
                    market_trade_failed(MARKET_INVALID_AMOUNT)
                } else {
                    execute_buy(data, owner, value as i64)
                }
            } else {
                execute_sell(data, owner, value)
            }
        }
        _ => market_trade_failed(MARKET_INVALID_AMOUNT),
    };
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(text),
            ),
        )
        .await?;
    Ok(())
}

/// 市場パネルを進行する（Python 版 MarketView）。
pub async fn drive_market_panel(
    ctx: &Context<'_>,
    data: &Data,
    mut message: Message,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "market:refresh" => {
                let embed = {
                    let mut market = data.market.lock().unwrap();
                    market_embed(&mut market, &data.wallet, owner)
                };
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(embed)
                                .components(market_components()),
                        ),
                    )
                    .await?;
            }
            "market:buy" | "market:sell" => {
                let buying = interaction.data.custom_id == "market:buy";
                run_trade_modal(ctx, data, &interaction, buying).await?;
                let embed = {
                    let mut market = data.market.lock().unwrap();
                    market_embed(&mut market, &data.wallet, owner)
                };
                let _ = message
                    .edit(http, serenity::EditMessage::new().embed(embed))
                    .await;
            }
            _ => {}
        }
    }
}

/// /market: 市場パネルを開く（Python 版 general:market の代替入口）。
#[poise::command(slash_command)]
pub async fn market(ctx: Context<'_>) -> Result<(), Error> {
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let embed = {
        let mut market = data.market.lock().unwrap();
        market_embed(&mut market, &data.wallet, owner)
    };
    let reply = ctx
        .send(
            CreateReply::default()
                .embed(embed)
                .components(market_components()),
        )
        .await?;
    let message = reply.message().await?.into_owned();
    drive_market_panel(&ctx, data, message, owner).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_feature() -> (MarketFeature, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-market-test-{}-{n}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        (
            MarketFeature::load_from(path.clone(), StdRng::seed_from_u64(7)),
            path,
        )
    }

    #[test]
    fn clean_state_restores_conservation() {
        let (mut feature, path) = temp_feature();
        feature.state.pool_token = 123.0;
        feature.sync();
        let reloaded = MarketFeature::load_from(path.clone(), StdRng::seed_from_u64(7));
        let held: f64 = reloaded.state.balances.values().sum();
        assert!((reloaded.state.pool_token + held - TOTAL_TOKEN_SUPPLY).abs() <= 0.01);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn buy_sell_roundtrip_keeps_conservation() {
        let (mut feature, _path) = temp_feature();
        feature.state.apply_buy("42", 10_000, None).expect("buy");
        let balance = feature.state.token_balance("42");
        assert!(balance > 0.0);
        feature
            .state
            .apply_sell("42", balance / 2.0, None)
            .expect("sell");
        let held: f64 = feature.state.balances.values().sum();
        assert!((feature.state.pool_token + held - TOTAL_TOKEN_SUPPLY).abs() <= 0.01);
    }
}
