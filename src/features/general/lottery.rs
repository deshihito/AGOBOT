//! 宝くじ配線（原本: src/core/game/lottery.py +
//! src/core/general/circulation/cog.py の show_lottery / open_lottery_buy /
//! execute_lottery_buy / settle_lottery / LotteryView / BuyLotteryView）。
//!
//! 状態は lottery.json に Python 版と同形式で保存する
//! （closes_at / drawn_at は ISO 8601 文字列、内部では i64 epoch）。
//! パネルは Python 版と同じく白基調のパネル PNG（lottery_panel_png）を
//! 添付し、フォントが無い環境ではテキスト Embed へフォールバックする。
//! 前回結果の当選者名は Python 版がユーザー名テキストだが、AGOBOT には
//! 名前キャッシュが無いためメンションで代替する（PNG 内にもメンション
//! 文字列がそのまま描かれる点が Python 版との差分）。
//!
//! TODO: 取引履歴（lottery_prize / lottery_buy）は DB 依存のため未記録。

use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use super::econ::{
    civil_from_days, epoch_from_iso, followup_text, iso_from_epoch, jst_day_number, now_secs,
    wait_owner_action,
};
use crate::features::game::board::load_board_font;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::game::lottery::{
    LotteryResult, LotteryRound, LotteryState, LotteryWinner, MAX_TICKETS_PER_USER, TICKET_PRICE,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome, NEW_USER_BALANCE};
use crate::logic::support::common::Json;
use crate::logic::support::messages::circulation_action_failed;
use crate::shared::economy_image::{render_panel_png, PanelHero, PanelRow, PanelSection};
use crate::shared::image::TextFont;
use crate::shared::json_store::{DirtyFlush, JsonStore};

use super::mining::MINING_COLOR;

const PANEL_TIMEOUT: Duration = Duration::from_secs(180);
const LOTTERY_FOOTER: &str = "チケットは1枚 100 AGO、1人10枚まで。抽選は毎日21:00 です。";
/// パネル PNG のファイル名（Python 版 LOTTERY_FILENAME）。
pub const LOTTERY_FILENAME: &str = "lottery_panel.png";
/// パネル PNG のアクセント色（Python 版 LOTTERY_ACCENT）。
const LOTTERY_ACCENT: (u8, u8, u8) = (230, 126, 34);

/// 宝くじの状態ストア。
pub struct LotteryFeature {
    file: JsonStore,
    pub state: LotteryState,
    rng: StdRng,
}

fn as_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => 0,
    }
}

fn epoch_or(value: Option<&Json>, default: i64) -> i64 {
    match value {
        Some(Json::Str(text)) => epoch_from_iso(text).map(|v| v as i64).unwrap_or(default),
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        _ => default,
    }
}

fn round_to_json(round: &LotteryRound) -> Json {
    let tickets: Vec<(String, Json)> = round
        .tickets
        .iter()
        .map(|(uid, count)| (uid.clone(), Json::Int(*count)))
        .collect();
    Json::Obj(vec![
        ("id".to_string(), Json::Int(round.id)),
        ("pool".to_string(), Json::Int(round.pool)),
        ("tickets".to_string(), Json::Obj(tickets)),
        (
            "closes_at".to_string(),
            Json::Str(iso_from_epoch(round.closes_at as f64)),
        ),
        ("boost".to_string(), Json::Int(round.boost)),
    ])
}

fn result_to_json(result: &LotteryResult) -> Json {
    let winners: Vec<Json> = result
        .winners
        .iter()
        .map(|winner| {
            Json::Obj(vec![
                ("user_id".to_string(), Json::Str(winner.user_id.clone())),
                ("tickets".to_string(), Json::Int(winner.tickets)),
                ("prize".to_string(), Json::Int(winner.prize)),
            ])
        })
        .collect();
    Json::Obj(vec![
        ("round_id".to_string(), Json::Int(result.round_id)),
        (
            "drawn_at".to_string(),
            Json::Str(iso_from_epoch(result.drawn_at as f64)),
        ),
        ("pool".to_string(), Json::Int(result.pool)),
        ("payout".to_string(), Json::Int(result.payout)),
        ("burned".to_string(), Json::Int(result.burned)),
        ("carryover".to_string(), Json::Int(result.carryover)),
        ("boost".to_string(), Json::Int(result.boost)),
        ("winners".to_string(), Json::Arr(winners)),
    ])
}

fn round_from_json(value: &Json) -> Option<LotteryRound> {
    let mut tickets = std::collections::HashMap::new();
    if let Some(Json::Obj(pairs)) = value.get("tickets") {
        for (uid, count) in pairs {
            tickets.insert(uid.clone(), as_i64(Some(count)));
        }
    }
    Some(LotteryRound {
        id: as_i64(value.get("id")),
        pool: as_i64(value.get("pool")),
        tickets,
        closes_at: epoch_or(value.get("closes_at"), 0),
        boost: as_i64(value.get("boost")),
    })
}

fn result_from_json(value: &Json) -> LotteryResult {
    let winners = match value.get("winners") {
        Some(Json::Arr(items)) => items
            .iter()
            .map(|winner| LotteryWinner {
                user_id: match winner.get("user_id") {
                    Some(Json::Str(text)) => text.clone(),
                    Some(Json::Int(n)) => n.to_string(),
                    _ => String::new(),
                },
                tickets: as_i64(winner.get("tickets")),
                prize: as_i64(winner.get("prize")),
            })
            .collect(),
        _ => Vec::new(),
    };
    LotteryResult {
        round_id: as_i64(value.get("round_id")),
        drawn_at: epoch_or(value.get("drawn_at"), 0),
        pool: as_i64(value.get("pool")),
        payout: as_i64(value.get("payout")),
        burned: as_i64(value.get("burned")),
        carryover: as_i64(value.get("carryover")),
        boost: as_i64(value.get("boost")),
        winners,
    }
}

impl LotteryFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("LOTTERY_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/lottery.json"));
        Self::load_from(path, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut state = LotteryState::default();
        if let Some(round) = file.state().get("round") {
            if !matches!(round, Json::Null) {
                state.round = round_from_json(round);
            }
        }
        if let Some(Json::Arr(items)) = file.state().get("history") {
            state.history = items.iter().map(result_from_json).collect();
        }
        Self { file, state, rng }
    }

    /// 締切確定（state と rng の同時借用を impl 内に閉じる）。
    fn settle_with_rng(&mut self, now: i64) -> Option<LotteryResult> {
        self.state.settle_if_due(now, &mut self.rng)
    }

    fn sync(&mut self) {
        let round = match &self.state.round {
            Some(round) => round_to_json(round),
            None => Json::Null,
        };
        let history: Vec<Json> = self.state.history.iter().map(result_to_json).collect();
        let root = Json::Obj(vec![
            ("round".to_string(), round),
            ("history".to_string(), Json::Arr(history)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }
}

/// 締切を過ぎた回があれば確定し、当選者へ賞金を払う（Python 版 settle_lottery）。
/// 国庫の出口（週次還流・宝くじブースト）もこの入口で lazy に進める。
pub fn settle_lottery(data: &Data) -> Option<LotteryResult> {
    let now = now_secs();
    let result = {
        let mut lottery = data.lottery.lock().unwrap();
        let result = lottery.settle_with_rng(now);
        // 国庫の出口（週次還流＋ブーストの現行ラウンドへの上乗せ）。
        {
            let mut gambling = data.gambling.lock().unwrap();
            gambling.pool_weekly_release(jst_day_number(now as f64));
            let boost = gambling.pool_take_lottery_boost();
            if boost > 0 {
                lottery.state.add_to_pool(boost, now);
            }
        }
        lottery.sync();
        result
    };
    let result = result?;
    for winner in &result.winners {
        if winner.prize <= 0 {
            continue;
        }
        let Ok(winner_id) = winner.user_id.parse::<u64>() else {
            continue;
        };
        match data.wallet.change_balance_with(
            winner_id,
            winner.prize,
            false,
            Some(NEW_USER_BALANCE),
        ) {
            ChangeOutcome::Updated(_) => {}
            _ => {
                tracing::error!(
                    "lottery: 宝くじ賞金の支払いに失敗しました。手動で払ってください: round={} user={} prize={}",
                    result.round_id,
                    winner.user_id,
                    winner.prize
                );
            }
        }
    }
    if result.burned > 0 {
        data.gambling
            .lock()
            .unwrap()
            .recycle_external_loss(result.burned);
    }
    Some(result)
}

/// 宝くじを買う（Python 版 execute_lottery_buy）。結果文を返す。
pub fn execute_lottery_buy(data: &Data, user_id: u64, count: i64) -> String {
    let uid = user_id.to_string();
    if let Some(message) = prison_block(data, user_id) {
        return circulation_action_failed(&message);
    }
    settle_lottery(data);
    let now = now_secs();
    if count <= 0 {
        return circulation_action_failed("購入枚数は1枚以上で指定してください。");
    }
    {
        let mut lottery = data.lottery.lock().unwrap();
        if count > lottery.state.remaining_allowance(&uid, now) {
            let owned = lottery.state.tickets_of(&uid, now);
            return circulation_action_failed(&format!(
                "チケットは1人{MAX_TICKETS_PER_USER}枚までです（現在 {owned} 枚購入済み）。"
            ));
        }
    }
    let total = TICKET_PRICE * count;
    let balance = match data.wallet.change_balance(user_id, -total, true) {
        ChangeOutcome::Updated(balance) => balance,
        ChangeOutcome::Insufficient => {
            return circulation_action_failed("コインが不足しています。");
        }
        ChangeOutcome::Failed => {
            return circulation_action_failed(
                "コインの更新に失敗しました。時間をおいて再試行してください。",
            );
        }
    };
    let owned = {
        let mut lottery = data.lottery.lock().unwrap();
        let result = lottery.state.add_tickets(&uid, count, now);
        lottery.sync();
        match result {
            Ok(owned) => owned,
            Err(error) => {
                // debit 済みなので返金する（失敗時は重大ログ＋運営連絡の文言）。
                match data.wallet.change_balance(user_id, total, false) {
                    ChangeOutcome::Updated(_) => return circulation_action_failed(&error),
                    _ => {
                        tracing::error!(
                            "lottery: 購入失敗時の返金に失敗しました。手動で返金してください: user={user_id} amount={total}"
                        );
                        return circulation_action_failed(&format!(
                            "{error} コインの返金にも失敗しました。運営へ連絡してください。"
                        ));
                    }
                }
            }
        }
    };
    let pool = {
        let mut lottery = data.lottery.lock().unwrap();
        lottery.state.current_round(now).pool
    };
    format!(
        "🎟️ **チケットを {count} 枚購入しました**（合計 {owned} 枚）\n\
         {} AGO ／ 賞金プール: {} AGO\n\
         コイン残高: {} AGO",
        fmt_thousands(total),
        fmt_thousands(pool),
        fmt_thousands(balance)
    )
}

/// 購入枚数セレクトの選択肢（Python 版 BuyLotteryView と同じ和集合）。
pub fn buy_counts(allowance: i64) -> Vec<i64> {
    let mut counts: Vec<i64> = [1, 2, 3, 5, 10]
        .into_iter()
        .filter(|count| *count <= allowance)
        .collect();
    if allowance > 0 && !counts.contains(&allowance) {
        counts.push(allowance);
    }
    counts.sort_unstable();
    counts.retain(|count| *count > 0);
    counts
}

fn buy_components(allowance: i64) -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = buy_counts(allowance)
        .iter()
        .map(|count| {
            CreateSelectMenuOption::new(
                format!("{count} 枚（{} AGO）", fmt_thousands(count * TICKET_PRICE)),
                count.to_string(),
            )
        })
        .collect();
    vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new("lottery:count", CreateSelectMenuKind::String { options })
            .placeholder("購入する枚数を選ぶ"),
    )]
}

/// パネル表示用のスナップショット（現行ラウンド・自分の枚数・前回結果）。
fn lottery_snapshot(data: &Data, user_id: u64) -> (LotteryRound, i64, Option<LotteryResult>) {
    let uid = user_id.to_string();
    let now = now_secs();
    let mut lottery = data.lottery.lock().unwrap();
    let round = lottery.state.current_round(now);
    let tickets = lottery.state.tickets_of(&uid, now);
    let last = lottery.state.last_result().cloned();
    (round, tickets, last)
}

/// 締切の表示文字列（JST の %m/%d %H:%M、Python 版 strftime と同じ）。
fn closes_text(round: &LotteryRound) -> String {
    let (_, month, day) = civil_from_days(jst_day_number(round.closes_at as f64));
    let jst_secs = (round.closes_at + 9 * 3600).rem_euclid(86_400);
    format!(
        "{month:02}/{day:02} {:02}:{:02}",
        jst_secs / 3600,
        (jst_secs % 3600) / 60
    )
}

/// 表示名キャッシュ（Python 版 user_names のモジュール内キャッシュ相当）。
fn name_cache() -> &'static std::sync::Mutex<crate::logic::general::user_names::NameCache> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<crate::logic::general::user_names::NameCache>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(crate::logic::general::user_names::NameCache::new()))
}

/// 前回結果の当選者表示名を解決する（Python 版 cached_display_name）。
/// fetch はせず、serenity のユーザークッシュ（bot.get_user 相当）と
/// 名前キャッシュだけで解決し、引けなければフォールバック名になる。
pub fn winner_names(
    http: &serenity::Context,
    data: &Data,
    user_id: u64,
) -> std::collections::HashMap<u64, String> {
    let (_, _, last) = lottery_snapshot(data, user_id);
    let mut names = std::collections::HashMap::new();
    if let Some(last) = last {
        let mut cache = name_cache().lock().unwrap();
        for winner in &last.winners {
            let Ok(uid) = winner.user_id.parse::<u64>() else {
                continue;
            };
            let bot_name = http
                .cache
                .user(serenity::UserId::new(uid))
                .map(|user| user.name.clone());
            let name = crate::logic::general::user_names::cached_display_name(
                &mut cache,
                &winner.user_id,
                None,
                bot_name.as_deref(),
                now_secs() as f64,
            );
            names.insert(uid, name);
        }
    }
    names
}

/// パネル PNG の (hero, sections) を組み立てる
/// （Python 版 lottery_panel_content 相当）。
/// 当選者のラベルは names の表示名（Python 版 cached_display_name）。
pub fn lottery_panel_content(
    round: &LotteryRound,
    tickets: i64,
    last: Option<&LotteryResult>,
    names: &std::collections::HashMap<u64, String>,
) -> (PanelHero, Vec<PanelSection>) {
    let hero = PanelHero::new(
        format!("第{}回 賞金プール", round.id),
        format!("{} AGO", fmt_thousands(round.pool)),
    )
    .with_sub(format!("締切 {}", closes_text(round)));
    let mut sections = vec![PanelSection::new(
        None,
        vec![PanelRow::new(
            "あなたのチケット",
            format!("{tickets} / {MAX_TICKETS_PER_USER} 枚"),
        )],
    )];
    if let Some(last) = last {
        let mut rows: Vec<PanelRow> = Vec::new();
        if last.winners.is_empty() {
            rows.push(PanelRow::new(
                "購入がなかったため、プールは次回へ繰り越しました",
                "",
            ));
        } else {
            for winner in &last.winners {
                let label = winner
                    .user_id
                    .parse::<u64>()
                    .ok()
                    .and_then(|uid| names.get(&uid).cloned())
                    .unwrap_or_else(|| {
                        crate::logic::general::user_names::fallback_name(&winner.user_id)
                    });
                rows.push(
                    PanelRow::new(label, format!("{} AGO", fmt_thousands(winner.prize)))
                        .with_sub(format!("{} 枚", winner.tickets)),
                );
            }
        }
        if last.boost > 0 {
            rows.push(PanelRow::new("国庫からの放出で賞金が上乗せされました", ""));
        }
        sections.push(PanelSection::new(
            Some(format!("前回（第{}回）の結果", last.round_id)),
            rows,
        ));
    }
    (hero, sections)
}

/// スナップショットからパネル PNG を描く（Python 版 lottery_panel_png）。
pub fn render_lottery_panel(
    font: &TextFont,
    round: &LotteryRound,
    tickets: i64,
    last: Option<&LotteryResult>,
    names: &std::collections::HashMap<u64, String>,
) -> Vec<u8> {
    let (hero, sections) = lottery_panel_content(round, tickets, last, names);
    render_panel_png(
        font,
        "宝くじ",
        &sections,
        LOTTERY_ACCENT,
        "",
        "",
        Some(&hero),
        &std::collections::HashMap::new(),
        "",
        "lottery-panel",
    )
}

/// Data からパネル PNG を生成する。フォントが無ければ None。
pub fn lottery_panel_png(
    data: &Data,
    user_id: u64,
    names: &std::collections::HashMap<u64, String>,
) -> Option<Vec<u8>> {
    let font = load_board_font()?;
    let (round, tickets, last) = lottery_snapshot(data, user_id);
    Some(render_lottery_panel(
        &font,
        &round,
        tickets,
        last.as_ref(),
        names,
    ))
}

/// 画像参照だけを持つ Embed（Python 版 _lottery_embed(image=True)）。
pub fn lottery_embed_image() -> CreateEmbed {
    CreateEmbed::new()
        .title("宝くじ")
        .colour(MINING_COLOR)
        .image(format!("attachment://{LOTTERY_FILENAME}"))
        .footer(serenity::CreateEmbedFooter::new(LOTTERY_FOOTER))
}

/// パネルの (Embed, 添付) を返す。PNG が生成できれば画像版、
/// できなければ従来のテキスト Embed（添付なし）。
pub fn lottery_message_parts(
    http: &serenity::Context,
    data: &Data,
    user_id: u64,
) -> (CreateEmbed, Option<CreateAttachment>) {
    let names = winner_names(http, data, user_id);
    match lottery_panel_png(data, user_id, &names) {
        Some(png) => (
            lottery_embed_image(),
            Some(CreateAttachment::bytes(png, LOTTERY_FILENAME.to_string())),
        ),
        None => (lottery_embed(data, user_id, &names), None),
    }
}

/// 宝くじパネルの Embed（Python 版 _lottery_embed のテキスト版）。
/// 当選者は names の表示名で出す（Python 版と同じ並び）。
pub fn lottery_embed(
    data: &Data,
    user_id: u64,
    names: &std::collections::HashMap<u64, String>,
) -> CreateEmbed {
    let (round, tickets, last) = lottery_snapshot(data, user_id);
    let closes = closes_text(&round);
    let mut embed = CreateEmbed::new()
        .title("宝くじ")
        .colour(MINING_COLOR)
        .field(
            format!("第{}回 賞金プール", round.id),
            format!("**{} AGO**", fmt_thousands(round.pool)),
            true,
        )
        .field("締切", closes, true)
        .field(
            "あなたのチケット",
            format!("{tickets} / {MAX_TICKETS_PER_USER} 枚"),
            true,
        )
        .footer(serenity::CreateEmbedFooter::new(LOTTERY_FOOTER));
    if let Some(last) = last {
        let mut lines: Vec<String> = Vec::new();
        if last.winners.is_empty() {
            lines.push("購入がなかったため、プールは次回へ繰り越しました".to_string());
        } else {
            for winner in &last.winners {
                let label = winner
                    .user_id
                    .parse::<u64>()
                    .ok()
                    .and_then(|uid| names.get(&uid).cloned())
                    .unwrap_or_else(|| {
                        crate::logic::general::user_names::fallback_name(&winner.user_id)
                    });
                lines.push(format!(
                    "・{label} — **{} AGO**（{}枚）",
                    fmt_thousands(winner.prize),
                    winner.tickets
                ));
            }
        }
        if last.boost > 0 {
            lines.push("🪙 国庫からの放出で賞金が上乗せされました".to_string());
        }
        embed = embed.field(
            format!("前回（第{}回）の結果", last.round_id),
            lines.join("\n"),
            false,
        );
    }
    embed
}

pub fn lottery_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("lottery:refresh")
            .label("更新")
            .style(ButtonStyle::Secondary),
        CreateButton::new("lottery:buy")
            .label("宝くじを買う")
            .style(ButtonStyle::Success),
    ])]
}

/// 宝くじパネルを進行する（Python 版 LotteryView + BuyLotteryView）。
/// 宝くじパネルを Components V2 で編集する（パネル画像つき）。
/// disabled=true でタイムアウト時と同じくボタンを無効化する。
async fn edit_lottery_panel(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    message_id: serenity::MessageId,
    data: &Data,
    owner: u64,
    disabled: bool,
) {
    let (embed, attachment) = lottery_message_parts(http, data, owner);
    let files: Vec<CreateAttachment> = attachment.into_iter().collect();
    let payload = if disabled {
        crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &lottery_components())
    } else {
        crate::shared::cv2::panel_edit_data(&embed, &lottery_components())
    };
    let _ = crate::shared::cv2::edit_message_with_files(
        &http.http, channel_id, message_id, &payload, files,
    )
    .await;
}

/// 購入パネル（枚数セレクト）を CV2 のまま無効化する。
async fn disable_buy_panel(http: &serenity::Context, message: &Message, allowance: i64) {
    let embed = CreateEmbed::new()
        .title("宝くじを買う")
        .colour(MINING_COLOR);
    let _ = crate::shared::cv2::edit_message(
        &http.http,
        message.channel_id,
        message.id,
        &crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &buy_components(allowance)),
    )
    .await;
}

pub async fn drive_lottery_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = message.channel_id;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            edit_lottery_panel(http, channel_id, message.id, data, owner, true).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "lottery:refresh" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                settle_lottery(data);
                edit_lottery_panel(http, channel_id, message.id, data, owner, false).await;
            }
            "lottery:buy" => {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                settle_lottery(data);
                let allowance = {
                    let mut lottery = data.lottery.lock().unwrap();
                    lottery
                        .state
                        .remaining_allowance(&owner.to_string(), now_secs())
                };
                if allowance <= 0 {
                    let _ = interaction
                        .create_followup(
                            http,
                            serenity::CreateInteractionResponseFollowup::new()
                                .content(circulation_action_failed(&format!(
                                    "チケットは1人{MAX_TICKETS_PER_USER}枚までです。"
                                )))
                                .ephemeral(true),
                        )
                        .await;
                    continue;
                }
                let buy_embed = CreateEmbed::new()
                    .title("宝くじを買う")
                    .colour(MINING_COLOR);
                let Ok(buy_message) = crate::shared::cv2::send_message(
                    &http.http,
                    channel_id,
                    &crate::shared::cv2::panel_data(&buy_embed, &buy_components(allowance)),
                )
                .await
                else {
                    continue;
                };
                drive_buy_panel(ctx, data, buy_message, owner).await?;
                edit_lottery_panel(http, channel_id, message.id, data, owner, false).await;
            }
            _ => {}
        }
    }
}

/// 購入パネル（枚数セレクト）を進行する。
async fn drive_buy_panel(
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
            let allowance = {
                let mut lottery = data.lottery.lock().unwrap();
                lottery
                    .state
                    .remaining_allowance(&owner.to_string(), now_secs())
            };
            disable_buy_panel(http, &message, allowance).await;
            return Ok(());
        };
        if interaction.data.custom_id != "lottery:count" {
            continue;
        }
        let count = match &interaction.data.kind {
            serenity::ComponentInteractionDataKind::StringSelect { values } => values
                .first()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0),
            _ => 0,
        };
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let text = execute_lottery_buy(data, owner, count);
        followup_text(http, &interaction, &text).await?;
        let allowance = {
            let mut lottery = data.lottery.lock().unwrap();
            lottery
                .state
                .remaining_allowance(&owner.to_string(), now_secs())
        };
        if allowance <= 0 {
            disable_buy_panel(http, &message, allowance).await;
            return Ok(());
        }
        let buy_embed = CreateEmbed::new()
            .title("宝くじを買う")
            .colour(MINING_COLOR);
        let _ = crate::shared::cv2::edit_message(
            &http.http,
            message.channel_id,
            message.id,
            &crate::shared::cv2::panel_edit_data(&buy_embed, &buy_components(allowance)),
        )
        .await;
    }
}

/// /general・マネーパネルから宝くじ購入だけを直接開く入口。
pub async fn open_buy_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    settle_lottery(data);
    let allowance = {
        let mut lottery = data.lottery.lock().unwrap();
        lottery
            .state
            .remaining_allowance(&owner.to_string(), now_secs())
    };
    if allowance <= 0 {
        respond_ephemeral(
            http,
            interaction,
            &circulation_action_failed(&format!("チケットは1人{MAX_TICKETS_PER_USER}枚までです。")),
        )
        .await?;
        return Ok(());
    }
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let buy_embed = CreateEmbed::new()
        .title("宝くじを買う")
        .colour(MINING_COLOR);
    let buy_message = crate::shared::cv2::send_message(
        &http.http,
        ctx.channel_id(),
        &crate::shared::cv2::panel_data(&buy_embed, &buy_components(allowance)),
    )
    .await?;
    drive_buy_panel(ctx, data, buy_message, owner).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_counts_matches_python_union() {
        assert_eq!(buy_counts(0), Vec::<i64>::new());
        assert_eq!(buy_counts(1), vec![1]);
        assert_eq!(buy_counts(4), vec![1, 2, 3, 4]);
        assert_eq!(buy_counts(7), vec![1, 2, 3, 5, 7]);
        assert_eq!(buy_counts(10), vec![1, 2, 3, 5, 10]);
    }

    #[test]
    fn lottery_panel_png_smoke() {
        let Some(font) = load_board_font() else {
            return;
        };
        let round = LotteryRound {
            id: 3,
            pool: 12_300,
            tickets: std::collections::HashMap::new(),
            closes_at: 1_700_000_000,
            boost: 0,
        };
        let last = LotteryResult {
            round_id: 2,
            drawn_at: 1_699_900_000,
            pool: 8_000,
            payout: 7_200,
            burned: 800,
            carryover: 0,
            boost: 500,
            winners: vec![LotteryWinner {
                user_id: "42".to_string(),
                tickets: 3,
                prize: 7_200,
            }],
        };
        let (hero, sections) =
            lottery_panel_content(&round, 2, Some(&last), &std::collections::HashMap::new());
        assert_eq!(hero.label, "第3回 賞金プール");
        assert_eq!(hero.value, "12,300 AGO");
        assert_eq!(sections.len(), 2);
        let png = render_lottery_panel(
            &font,
            &round,
            2,
            Some(&last),
            &std::collections::HashMap::new(),
        );
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), 1000);
    }

    #[test]
    fn lottery_state_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-lottery-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = LotteryFeature::load_from(path.clone(), StdRng::seed_from_u64(3));
        feature.state.add_tickets("42", 3, 1_700_000_000).unwrap();
        feature.sync();
        let reloaded = LotteryFeature::load_from(path.clone(), StdRng::seed_from_u64(3));
        let round = reloaded.state.round.as_ref().unwrap();
        assert_eq!(round.tickets["42"], 3);
        assert_eq!(round.pool, 3 * TICKET_PRICE);
        let _ = std::fs::remove_file(&path);
    }
}
