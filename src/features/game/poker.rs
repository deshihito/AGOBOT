//! ポーカー（5枚ドロー）の Discord 配線。
//! 元: core/game/poker/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー
//! （30秒・2〜6人）→バイインパネル（90秒、額セレクト＋募集主の開始）
//! →ハンド繰り返し（アンティ→ベット→ドロー→ショーダウン→継続確認）。
//! ここでは `/poker` スラッシュコマンドから同じ進行を行う。
//! チップは LocalWallet のコインと等価で出入りし、預かり分は
//! data/poker_chips.json の台帳（ChipCustodyStore）に都度記録する。
//! 起動時（コマンド開始時）の未精算返金も Python 版どおり初回のみ行う。
//! 勝者（払い戻しを受けた人）は party_ranking へ記録する。
//!
//! TODO(未移植への依存):
//! - 残高は実 DB（Supabase users）でなく LocalWallet で代替する
//!   （他のギャンブル配線と同じ）。取引履歴（transaction_history）への
//!   記録は DB 配線時に追加する。
//! - 手札画像は Python 版が共通トランプ基盤で描くのに対し、ここでは
//!   本人の手札はテキスト表示、ショーダウンだけ shared/image 基盤で
//!   カード列を描画する（公開範囲・番号対応は同一）。
//! - パネルは Components V2 の代替として Embed＋セレクト/ボタンで送る。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use image::RgbaImage;
use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::poker::{
    deck, evaluate, settle_hand, BetAction, BettingRound, ANTE, BUYIN_OPTIONS, MAX_PLAYERS,
    REBUY_MAX_STACK,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::support::common::{parse_json, Json};
use crate::shared::image::{draw_rounded_rect, draw_text_centered, rgba, to_png_bytes, TextFont};
use crate::shared::json_store::{DirtyFlush, JsonStore};

use super::board::{board_attachment, load_board_font};
use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::party::record_wins;
use super::{data_file, prison_block};

pub const GAME_ID: &str = "poker";
const RECRUIT_SECONDS: u64 = 30;
const BUYIN_SECONDS: u64 = 90;
const BET_SECONDS: u64 = 60;
const DRAW_SECONDS: u64 = 60;
const CONTINUE_SECONDS: u64 = 45;
const SHOWDOWN_FILE: &str = "poker_showdown.png";

// ---------------------------------------------------------------------------
// チップ台帳（元: ChipCustodyStore）
// ---------------------------------------------------------------------------

/// 台帳の保存先（Python 版 chips_path: 環境変数 POKER_CHIPS_PATH 優先）。
pub fn chips_path() -> PathBuf {
    match std::env::var_os("POKER_CHIPS_PATH") {
        Some(path) => PathBuf::from(path),
        None => data_file("poker_chips.json"),
    }
}

/// 預かりチップの台帳。{channel_id: {user_id: amount}} を JSON で保持する。
pub struct ChipCustodyStore {
    store: JsonStore,
}

impl ChipCustodyStore {
    pub fn load() -> Self {
        Self::load_from(chips_path())
    }

    pub fn load_from(path: PathBuf) -> Self {
        // 台帳は金額が動くたびに書き出す（Python 版 _save は毎回）。
        let store = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        Self { store }
    }

    /// 台帳ファイルの内容を読む（テスト用。Python 版 __init__ の読み込み）。
    pub fn from_json_text(text: &str) -> HashMap<u64, HashMap<u64, i64>> {
        let mut out: HashMap<u64, HashMap<u64, i64>> = HashMap::new();
        let Some(Json::Obj(channels)) = parse_json(text) else {
            return out;
        };
        for (channel, users) in channels {
            let Ok(channel_id) = channel.parse::<u64>() else {
                continue;
            };
            let Json::Obj(users) = users else {
                continue;
            };
            let mut map = HashMap::new();
            for (uid, amount) in users {
                let (Ok(uid), value) = (uid.parse::<u64>(), amount) else {
                    continue;
                };
                let value = match value {
                    Json::Int(v) => v,
                    Json::Num(v) => v as i64,
                    _ => continue,
                };
                if value > 0 {
                    map.insert(uid, value);
                }
            }
            if !map.is_empty() {
                out.insert(channel_id, map);
            }
        }
        out
    }

    pub fn set(&mut self, channel_id: u64, user_id: u64, amount: i64) {
        self.store.update(|root| {
            if !matches!(root, Json::Obj(_)) {
                *root = Json::Obj(Vec::new());
            }
            let Json::Obj(channels) = root else { return };
            let ckey = channel_id.to_string();
            let pos = match channels.iter().position(|(k, _)| *k == ckey) {
                Some(i) => i,
                None => {
                    channels.push((ckey, Json::Obj(Vec::new())));
                    channels.len() - 1
                }
            };
            if let Json::Obj(users) = &mut channels[pos].1 {
                let ukey = user_id.to_string();
                if amount > 0 {
                    if let Some((_, v)) = users.iter_mut().find(|(k, _)| *k == ukey) {
                        *v = Json::Int(amount);
                    } else {
                        users.push((ukey, Json::Int(amount)));
                    }
                } else {
                    users.retain(|(k, _)| *k != ukey);
                }
            }
            if matches!(&channels[pos].1, Json::Obj(users) if users.is_empty()) {
                channels.remove(pos);
            }
        });
    }

    /// {channel_id: {user_id: amount}} のコピー（元: entries）。
    pub fn entries(&self) -> HashMap<u64, HashMap<u64, i64>> {
        let mut out: HashMap<u64, HashMap<u64, i64>> = HashMap::new();
        let state = self.store.state();
        if let Json::Obj(channels) = state {
            for (channel, users) in channels {
                let Ok(channel_id) = channel.parse::<u64>() else {
                    continue;
                };
                let Json::Obj(users) = users else {
                    continue;
                };
                let mut map = HashMap::new();
                for (uid, amount) in users {
                    let (Ok(uid), value) = (uid.parse::<u64>(), amount) else {
                        continue;
                    };
                    let value = match value {
                        Json::Int(v) => *v,
                        Json::Num(v) => *v as i64,
                        _ => continue,
                    };
                    if value > 0 {
                        map.insert(uid, value);
                    }
                }
                if !map.is_empty() {
                    out.insert(channel_id, map);
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// テーブル状態（元: PokerTable）
// ---------------------------------------------------------------------------

pub struct Table {
    pub channel_id: u64,
    pub guild_id: u64,
    pub host_id: u64,
    /// 参加者（着席順）。
    pub players: Vec<u64>,
    pub names: HashMap<u64, String>,
    /// uid(i64) -> チップ（バイイン済みの人だけ）。
    pub stacks: HashMap<i64, i64>,
    pub hands: HashMap<i64, Vec<String>>,
    pub deck: Vec<String>,
    pub submitted: HashSet<i64>,
    pub leaving: HashSet<i64>,
    pub ready: HashSet<u64>,
    pub start_requested: bool,
    pub close_requested: bool,
    pub hands_played: i64,
    pub phase: &'static str,
}

impl Table {
    fn stack_of(&self, user_id: u64) -> i64 {
        self.stacks.get(&(user_id as i64)).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// カード描画（元: showdown_png / render_card_rows。描画で代替）
// ---------------------------------------------------------------------------

fn card_colors(card: &str) -> (u8, u8, u8) {
    if card.contains('♥') || card.contains('♦') {
        (196, 40, 40)
    } else {
        (30, 30, 36)
    }
}

/// ショーダウン PNG。各プレイヤーの手札をラベル付きの行で描く。
pub fn render_showdown(rows: &[(String, Vec<String>)], font: Option<&TextFont>) -> Vec<u8> {
    let card_w: u32 = 62;
    let card_h: u32 = 84;
    let label_h: u32 = 30;
    let row_h = label_h + card_h + 14;
    let width = 5 * (card_w + 8) + 16;
    let height = 44 + rows.len() as u32 * row_h + 8;
    let mut img = RgbaImage::from_pixel(width, height, rgba((24, 60, 40)));
    if let Some(font) = font {
        draw_text_centered(
            &mut img,
            (width / 2) as i32,
            22,
            "ショーダウン",
            font,
            26.0,
            rgba((255, 255, 255)),
        );
        for (i, (label, hand)) in rows.iter().enumerate() {
            let y = 44 + i as u32 * row_h;
            draw_text_centered(
                &mut img,
                (width / 2) as i32,
                (y + label_h / 2) as i32,
                label,
                font,
                22.0,
                rgba((255, 255, 255)),
            );
            for (j, card) in hand.iter().enumerate() {
                let x = 8 + j as u32 * (card_w + 8);
                let cy = y + label_h;
                draw_rounded_rect(
                    &mut img,
                    x as i32,
                    cy as i32,
                    card_w,
                    card_h,
                    8,
                    Some(rgba((250, 250, 248))),
                    None,
                );
                let (r, g, b) = card_colors(card);
                draw_text_centered(
                    &mut img,
                    (x + card_w / 2) as i32,
                    (cy + card_h / 2) as i32,
                    card,
                    font,
                    26.0,
                    rgba((r, g, b)),
                );
            }
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// コイン移動（元: buy_in / cash_out / _refund_orphaned）
// ---------------------------------------------------------------------------

/// コイン→チップ。(成功可否, メッセージ) を返す（元: buy_in）。
fn buy_in(data: &Data, t: &mut Table, user_id: u64, amount: i64) -> (bool, String) {
    if let Some(blocked) = prison_block(data, user_id) {
        return (false, blocked);
    }
    if !t.players.contains(&user_id) {
        return (false, "このテーブルに参加していません。".to_string());
    }
    if !BUYIN_OPTIONS.contains(&amount) {
        return (false, "バイイン額が不正です。".to_string());
    }
    if t.phase == "buyin" && t.stack_of(user_id) > 0 {
        return (false, "すでにバイイン済みです。".to_string());
    }
    if t.phase == "continue" && t.stack_of(user_id) >= REBUY_MAX_STACK {
        return (
            false,
            format!("リバイインはスタックが {REBUY_MAX_STACK} 未満のときだけできます。"),
        );
    }
    if t.phase != "buyin" && t.phase != "continue" {
        return (false, "今はバイインできません。".to_string());
    }
    match data.wallet.change_balance(user_id, -amount, true) {
        ChangeOutcome::Insufficient => (
            false,
            format!(
                "残高が不足しています（{} AGO 必要です）。",
                fmt_thousands(amount)
            ),
        ),
        ChangeOutcome::Failed => (
            false,
            "バイインの処理に失敗しました。もう一度お試しください。".to_string(),
        ),
        ChangeOutcome::Updated(_) => {
            let new_stack = t.stack_of(user_id) + amount;
            t.stacks.insert(user_id as i64, new_stack);
            data.poker_custody
                .lock()
                .unwrap()
                .set(t.channel_id, user_id, new_stack);
            (
                true,
                format!(
                    "{} チップをバイインしました（残りスタック {}）。",
                    fmt_thousands(amount),
                    fmt_thousands(new_stack)
                ),
            )
        }
    }
}

/// 残チップ→コイン。成功したら true（元: cash_out）。
fn cash_out(data: &Data, t: &mut Table, user_id: u64) -> bool {
    if prison_block(data, user_id).is_some() {
        return false;
    }
    let amount = t.stack_of(user_id);
    if amount <= 0 {
        t.stacks.remove(&(user_id as i64));
        data.poker_custody
            .lock()
            .unwrap()
            .set(t.channel_id, user_id, 0);
        return true;
    }
    match data.wallet.change_balance_with(
        user_id,
        amount,
        false,
        Some(crate::logic::general::wallet::NEW_USER_BALANCE),
    ) {
        ChangeOutcome::Updated(_) => {
            t.stacks.insert(user_id as i64, 0);
            data.poker_custody
                .lock()
                .unwrap()
                .set(t.channel_id, user_id, 0);
            true
        }
        _ => false,
    }
}

/// 起動時の未精算返金（初回のみ。元: _refund_orphaned）。
fn refund_orphaned(data: &Data) {
    if data
        .poker_refunded
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        return;
    }
    let live: HashSet<u64> = data.poker_active_channels.lock().unwrap().clone();
    let entries = data.poker_custody.lock().unwrap().entries();
    for (channel_id, users) in entries {
        if live.contains(&channel_id) {
            continue;
        }
        for (uid, amount) in users {
            let ok = matches!(
                data.wallet.change_balance_with(
                    uid,
                    amount,
                    false,
                    Some(crate::logic::general::wallet::NEW_USER_BALANCE),
                ),
                ChangeOutcome::Updated(_)
            );
            if ok {
                data.poker_custody.lock().unwrap().set(channel_id, uid, 0);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// パネル部品
// ---------------------------------------------------------------------------

fn panel_embed(title: &str, body: &str) -> CreateEmbed {
    CreateEmbed::new().title(title).description(body)
}

fn buyin_select() -> CreateSelectMenu {
    let options = BUYIN_OPTIONS
        .iter()
        .map(|amount| {
            CreateSelectMenuOption::new(
                format!(
                    "{} チップ（{} AGO）",
                    fmt_thousands(*amount),
                    fmt_thousands(*amount)
                ),
                amount.to_string(),
            )
        })
        .collect::<Vec<_>>();
    CreateSelectMenu::new("poker:buyin", CreateSelectMenuKind::String { options })
        .placeholder("バイイン額を選ぶ（コイン→チップ）")
}

fn buyin_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::SelectMenu(buyin_select()),
        CreateActionRow::Buttons(vec![CreateButton::new("poker:start")
            .label("開始する（募集主）")
            .style(ButtonStyle::Success)]),
    ]
}

fn betting_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("poker:call")
                .label("コール／チェック")
                .style(ButtonStyle::Primary),
            CreateButton::new("poker:raise")
                .label("レイズ（+20）")
                .style(ButtonStyle::Success),
            CreateButton::new("poker:fold")
                .label("フォールド")
                .style(ButtonStyle::Danger),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("poker:hand")
                .label("手札を見る")
                .style(ButtonStyle::Secondary),
            CreateButton::new("poker:leave")
                .label("退出（フォールドして離脱）")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

fn draw_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("poker:exchange")
            .label("手札を確認して交換")
            .style(ButtonStyle::Primary),
        CreateButton::new("poker:leave")
            .label("このハンドで退出")
            .style(ButtonStyle::Secondary),
    ])]
}

fn continue_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::SelectMenu(buyin_select()),
        CreateActionRow::Buttons(vec![
            CreateButton::new("poker:next")
                .label("次のハンドへ")
                .style(ButtonStyle::Success),
            CreateButton::new("poker:leave_table")
                .label("退出（チップをコインに精算）")
                .style(ButtonStyle::Danger),
            CreateButton::new("poker:close")
                .label("テーブルを閉じる（募集主）")
                .style(ButtonStyle::Secondary),
        ]),
    ]
}

fn hand_text(t: &Table, user_id: u64) -> String {
    match t.hands.get(&(user_id as i64)) {
        Some(hand) => hand.join(" "),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------
// パネル本文（元: _buyin_body / _betting_body / _draw_body / _continue_body）
// ---------------------------------------------------------------------------

fn buyin_body(t: &Table) -> String {
    let mut lines = vec![
        "バイイン額を選んでください。募集主が「開始する」を押すか、全員がバイインすると対局が始まります。".to_string(),
        String::new(),
    ];
    for uid in &t.players {
        let stack = t.stack_of(*uid);
        let state = if stack > 0 {
            format!("{} チップ", fmt_thousands(stack))
        } else {
            "未バイイン".to_string()
        };
        lines.push(format!(
            "{}: {}",
            t.names.get(uid).cloned().unwrap_or_default(),
            state
        ));
    }
    lines.join("\n")
}

fn betting_body(t: &Table, round: &BettingRound, current: i64) -> String {
    let pot: i64 = round.contributions.values().sum::<i64>() + ANTE * round.order.len() as i64;
    let mut lines = vec![
        format!("ポット: {} チップ", fmt_thousands(pot)),
        String::new(),
    ];
    for uid in &round.order {
        let name = t.names.get(&(*uid as u64)).cloned().unwrap_or_default();
        let mut state = if round.folded.contains(uid) {
            "フォールド".to_string()
        } else {
            format!(
                "ベット {} / スタック {}",
                fmt_thousands(round.contributions.get(uid).copied().unwrap_or(0)),
                fmt_thousands(t.stacks.get(uid).copied().unwrap_or(0))
            )
        };
        if t.leaving.contains(uid) {
            state.push_str("（退出予定）");
        }
        lines.push(format!("{name}: {state}"));
    }
    lines.push(String::new());
    let need = round.to_call(current);
    if need > 0 {
        lines.push(format!(
            "<@{}> の番です。コールには {} チップ必要です。",
            current,
            fmt_thousands(need)
        ));
    } else {
        lines.push(format!("<@{}> の番です（チェック可能）。", current));
    }
    lines.join("\n")
}

fn draw_body(t: &Table, live: &[i64]) -> String {
    let mut lines = vec![
        "カードを交換する人は「手札を確認して交換」を押してください（最大3枚）。交換しない場合はそのままお待ちください。".to_string(),
        String::new(),
    ];
    for uid in live {
        let done = if t.submitted.contains(uid) {
            "交換済み"
        } else {
            "選択中"
        };
        lines.push(format!(
            "{}: {done}",
            t.names.get(&(*uid as u64)).cloned().unwrap_or_default()
        ));
    }
    lines.join("\n")
}

fn continue_body(t: &Table) -> String {
    let mut lines = vec![
        "続ける人は「次のハンドへ」を押してください。全員が押すと次のハンドが始まります。"
            .to_string(),
        String::new(),
    ];
    for uid in &t.players {
        let stack = t.stack_of(*uid);
        let mut state = if stack >= ANTE {
            format!("{} チップ", fmt_thousands(stack))
        } else {
            format!("{} チップ（アンティ不足）", fmt_thousands(stack))
        };
        if t.ready.contains(uid) {
            state.push_str("・準備OK");
        }
        lines.push(format!(
            "{}: {state}",
            t.names.get(uid).cloned().unwrap_or_default()
        ));
    }
    lines.join("\n")
}

async fn edit_panel(
    http: &serenity::Http,
    panel: &mut Message,
    title: &str,
    body: &str,
    components: Vec<CreateActionRow>,
) {
    let _ = panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(title, body))
                .components(components),
        )
        .await;
}

fn signature(round: &BettingRound, current: i64) -> (i64, i64, usize, Vec<(i64, i64)>) {
    let mut contributions: Vec<(i64, i64)> =
        round.contributions.iter().map(|(k, v)| (*k, *v)).collect();
    contributions.sort();
    (
        current,
        round.current_bet,
        round.folded.len(),
        contributions,
    )
}

fn sync_custody(data: &Data, t: &Table) {
    let mut custody = data.poker_custody.lock().unwrap();
    for uid in &t.players {
        custody.set(t.channel_id, *uid, t.stack_of(*uid));
    }
}

// ---------------------------------------------------------------------------
// フェーズ駆動
// ---------------------------------------------------------------------------

async fn buyin_phase(ctx: Context<'_>, t: &mut Table, panel: &mut Message) {
    let http = ctx.serenity_context().http.clone();
    let shard = ctx.serenity_context().shard.clone();
    edit_panel(
        &http,
        panel,
        "🃏 ポーカー｜バイイン",
        &buyin_body(t),
        buyin_components(),
    )
    .await;
    let mut stream = panel.await_component_interactions(&shard).stream();
    let deadline = std::time::Instant::now() + Duration::from_secs(BUYIN_SECONDS);
    let mut rendered = (t.stacks.len(), t.start_requested);
    while std::time::Instant::now() < deadline {
        if t.start_requested && t.stacks.len() >= 2 {
            break;
        }
        if t.players.iter().all(|u| t.stack_of(*u) > 0) && t.stacks.len() >= 2 {
            break;
        }
        if let Ok(Some(interaction)) =
            tokio::time::timeout(Duration::from_secs(1), stream.next()).await
        {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "poker:buyin" => {
                    let amount = super::board::select_value(&interaction)
                        .and_then(|v| v.parse::<i64>().ok())
                        .unwrap_or(0);
                    let (_, message) = buy_in(ctx.data(), t, uid, amount);
                    let _ = respond_ephemeral(ctx.serenity_context(), &interaction, &message).await;
                }
                "poker:start" => {
                    if uid != t.host_id {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "開始できるのは募集主だけです。",
                        )
                        .await;
                    } else if t.stacks.len() < 2 {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "バイインした人が2人未満です。",
                        )
                        .await;
                    } else {
                        t.start_requested = true;
                        let _ =
                            super::board::defer_update(ctx.serenity_context(), &interaction).await;
                    }
                }
                _ => {
                    let _ = super::board::defer_update(ctx.serenity_context(), &interaction).await;
                }
            }
        }
        let now_state = (t.stacks.len(), t.start_requested);
        if now_state != rendered {
            rendered = now_state;
            edit_panel(
                &http,
                panel,
                "🃏 ポーカー｜バイイン",
                &buyin_body(t),
                buyin_components(),
            )
            .await;
        }
    }
}

async fn betting_phase(
    ctx: Context<'_>,
    t: &mut Table,
    panel: &mut Message,
    round: &mut BettingRound,
) {
    let http = ctx.serenity_context().http.clone();
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = panel.await_component_interactions(&shard).stream();
    while !round.is_complete(&t.stacks) {
        let Some(current) = round.current_player(&t.stacks) else {
            break;
        };
        if t.leaving.contains(&current) {
            let _ = round.act(&mut t.stacks, current, BetAction::Fold);
            continue;
        }
        edit_panel(
            &http,
            panel,
            "🃏 ポーカー｜ベット",
            &betting_body(t, round, current),
            betting_components(),
        )
        .await;
        let sig = signature(round, current);
        let deadline = std::time::Instant::now() + Duration::from_secs(BET_SECONDS);
        while std::time::Instant::now() < deadline {
            if let Ok(Some(interaction)) =
                tokio::time::timeout(Duration::from_secs(1), stream.next()).await
            {
                handle_betting_interaction(ctx, t, round, current, &interaction).await;
            }
            if round.is_complete(&t.stacks) {
                break;
            }
            match round.current_player(&t.stacks) {
                Some(now) if signature(round, now) != sig => break,
                None => break,
                _ => {}
            }
        }
        // 時間切れ: シグネチャが変わっていなければ自動で処理する。
        if !round.is_complete(&t.stacks)
            && round.current_player(&t.stacks) == Some(current)
            && signature(round, current) == sig
        {
            let action = if round.to_call(current) == 0 {
                BetAction::Call
            } else {
                BetAction::Fold
            };
            let _ = round.act(&mut t.stacks, current, action);
        }
    }
}

async fn handle_betting_interaction(
    ctx: Context<'_>,
    t: &mut Table,
    round: &mut BettingRound,
    current: i64,
    interaction: &ComponentInteraction,
) {
    let uid = interaction.user.id.get();
    match interaction.data.custom_id.as_str() {
        "poker:hand" => {
            if !t.players.contains(&uid) {
                let _ = respond_ephemeral(
                    ctx.serenity_context(),
                    interaction,
                    "このテーブルに参加していません。",
                )
                .await;
            } else {
                let _ = respond_ephemeral(
                    ctx.serenity_context(),
                    interaction,
                    &format!("あなたの手札: {}", hand_text(t, uid)),
                )
                .await;
            }
        }
        "poker:leave" => {
            if !t.players.contains(&uid) {
                let _ = respond_ephemeral(
                    ctx.serenity_context(),
                    interaction,
                    "このテーブルに参加していません。",
                )
                .await;
                return;
            }
            let _ = super::board::defer_update(ctx.serenity_context(), interaction).await;
            t.leaving.insert(uid as i64);
            if current == uid as i64 {
                let _ = round.act(&mut t.stacks, current, BetAction::Fold);
            }
        }
        "poker:call" | "poker:raise" | "poker:fold" => {
            if uid as i64 != current {
                let _ = respond_ephemeral(
                    ctx.serenity_context(),
                    interaction,
                    "あなたの番ではありません。",
                )
                .await;
                return;
            }
            let _ = super::board::defer_update(ctx.serenity_context(), interaction).await;
            let action = match interaction.data.custom_id.as_str() {
                "poker:call" => BetAction::Call,
                "poker:raise" => BetAction::Raise,
                _ => BetAction::Fold,
            };
            let _ = round.act(&mut t.stacks, uid as i64, action);
        }
        _ => {
            let _ = super::board::defer_update(ctx.serenity_context(), interaction).await;
        }
    }
}

async fn draw_phase(ctx: Context<'_>, t: &mut Table, panel: &mut Message, live: &[i64]) {
    let http = ctx.serenity_context().http.clone();
    let shard = ctx.serenity_context().shard.clone();
    edit_panel(
        &http,
        panel,
        "🃏 ポーカー｜カード交換",
        &draw_body(t, live),
        draw_components(),
    )
    .await;
    let mut stream = panel.await_component_interactions(&shard).stream();
    let deadline = std::time::Instant::now() + Duration::from_secs(DRAW_SECONDS);
    while std::time::Instant::now() < deadline {
        if live.iter().all(|uid| t.submitted.contains(uid)) {
            break;
        }
        if let Ok(Some(interaction)) =
            tokio::time::timeout(Duration::from_secs(1), stream.next()).await
        {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "poker:exchange" => {
                    if !live.contains(&(uid as i64)) || t.submitted.contains(&(uid as i64)) {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "今は交換できません。",
                        )
                        .await;
                        continue;
                    }
                    run_exchange(ctx, t, uid, &interaction).await;
                }
                "poker:leave" => {
                    if !live.contains(&(uid as i64)) {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "対象ではありません。",
                        )
                        .await;
                        continue;
                    }
                    let _ = super::board::defer_update(ctx.serenity_context(), &interaction).await;
                    t.leaving.insert(uid as i64);
                    t.submitted.insert(uid as i64);
                }
                _ => {
                    let _ = super::board::defer_update(ctx.serenity_context(), &interaction).await;
                }
            }
            edit_panel(
                &http,
                panel,
                "🃏 ポーカー｜カード交換",
                &draw_body(t, live),
                draw_components(),
            )
            .await;
        }
    }
}

/// カード交換の ephemeral フロー（元: ExchangeButton → DiscardSelect）。
async fn run_exchange(
    ctx: Context<'_>,
    t: &mut Table,
    user_id: u64,
    interaction: &ComponentInteraction,
) {
    let http = ctx.serenity_context().http.clone();
    let shard = ctx.serenity_context().shard.clone();
    let hand = match t.hands.get(&(user_id as i64)) {
        Some(hand) => hand.clone(),
        None => return,
    };
    let options = hand
        .iter()
        .enumerate()
        .map(|(i, card)| {
            CreateSelectMenuOption::new(format!("{}: {}", i + 1, card), (i + 1).to_string())
        })
        .collect::<Vec<_>>();
    let select = CreateSelectMenu::new("poker:discard", CreateSelectMenuKind::String { options })
        .placeholder("捨てるカード（最大3枚）")
        .min_values(0)
        .max_values(3);
    let content = format!(
        "あなたの手札: {}\n捨てるカードを選んでください（選ばなければ交換なし）。",
        hand.join(" ")
    );
    let Ok(msg) = start_ephemeral(
        ctx.serenity_context(),
        interaction,
        &content,
        vec![CreateActionRow::SelectMenu(select)],
    )
    .await
    else {
        return;
    };
    let mut stream = Box::pin(
        msg.await_component_interactions(&shard)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    let mut picked: Vec<String> = Vec::new();
    while let Some(select) = stream.next().await {
        if select.user.id.get() != user_id {
            continue;
        }
        picked = match &select.data.kind {
            serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
            _ => Vec::new(),
        };
        let _ = select
            .create_response(
                &http,
                serenity::CreateInteractionResponse::UpdateMessage(
                    serenity::CreateInteractionResponseMessage::new()
                        .content("交換しました。")
                        .components(vec![]),
                ),
            )
            .await;
        break;
    }
    let mut indices: Vec<usize> = picked
        .iter()
        .filter_map(|v| v.parse::<usize>().ok())
        .map(|v| v - 1)
        .filter(|i| *i < hand.len())
        .collect();
    indices.sort_unstable_by(|a, b| b.cmp(a));
    indices.dedup();
    if let Some(hand_mut) = t.hands.get_mut(&(user_id as i64)) {
        for i in indices {
            if let Some(card) = t.deck.pop() {
                hand_mut[i] = card;
            }
        }
    }
    t.submitted.insert(user_id as i64);
}

/// 1 ハンドの進行（元: _run_hand）。
async fn run_hand(ctx: Context<'_>, t: &mut Table, panel: &mut Message) {
    let http = ctx.serenity_context().http.clone();
    let mut rng = rand::rngs::StdRng::from_entropy();
    t.deck = deck();
    t.deck.shuffle(&mut rng);
    t.hands.clear();
    t.submitted.clear();
    let seated: Vec<i64> = t
        .players
        .iter()
        .map(|u| *u as i64)
        .filter(|uid| t.stacks.get(uid).copied().unwrap_or(0) >= ANTE)
        .collect();
    let mut contributions: HashMap<i64, i64> = HashMap::new();
    for uid in &seated {
        if let Some(stack) = t.stacks.get_mut(uid) {
            *stack -= ANTE;
        }
        contributions.insert(*uid, ANTE);
    }
    sync_custody(ctx.data(), t);
    for uid in &seated {
        let hand: Vec<String> = (0..5).filter_map(|_| t.deck.pop()).collect();
        t.hands.insert(*uid, hand);
    }
    let order = seated.clone();
    let mut round = BettingRound::new(order.clone());
    betting_phase(ctx, t, panel, &mut round).await;
    for (uid, amount) in &round.contributions {
        *contributions.entry(*uid).or_insert(0) += amount;
    }
    let mut folded: HashSet<i64> = round.folded.clone();
    let live: Vec<i64> = order
        .iter()
        .cloned()
        .filter(|uid| !folded.contains(uid))
        .collect();
    if live.len() > 1 {
        draw_phase(ctx, t, panel, &live).await;
    }
    for uid in &order {
        if t.leaving.contains(uid) {
            folded.insert(*uid);
        }
    }
    let revealed: Vec<i64> = order
        .iter()
        .cloned()
        .filter(|uid| !folded.contains(uid))
        .collect();
    let mut scores = HashMap::new();
    for uid in &revealed {
        if let Some(hand) = t.hands.get(uid) {
            scores.insert(*uid, evaluate(hand).0);
        }
    }
    let (payouts, rake) = settle_hand(&mut t.stacks, &order, &contributions, &folded, &scores);
    sync_custody(ctx.data(), t);
    let winners: Vec<u64> = payouts
        .iter()
        .filter(|(_, amount)| **amount > 0)
        .map(|(uid, _)| *uid as u64)
        .collect();
    if !winners.is_empty() {
        record_wins(ctx.data(), t.guild_id, GAME_ID, &winners);
    }
    // ショーダウン表示。
    let mut lines: Vec<String> = Vec::new();
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    for uid in &order {
        let name = t.names.get(&(*uid as u64)).cloned().unwrap_or_default();
        let hand = t.hands.get(uid).cloned().unwrap_or_default();
        if folded.contains(uid) {
            lines.push(format!("{name}: フォールド"));
        } else {
            let (_, hand_name) = evaluate(&hand);
            rows.push((format!("{name}（{hand_name}）"), hand.clone()));
            lines.push(format!("{name}: {}（{}）", hand.join(" "), hand_name));
        }
        if let Some(amount) = payouts.get(uid) {
            if *amount > 0 {
                lines.push(format!(
                    "→ {} が {} チップ獲得",
                    name,
                    fmt_thousands(*amount)
                ));
            }
        }
    }
    if rake > 0 {
        lines.push(format!("レーキ（5%）: {} チップ", fmt_thousands(rake)));
    }
    let font = load_board_font();
    let png = render_showdown(&rows, font.as_ref());
    let _ = panel
        .edit(
            &http,
            EditMessage::new()
                .embed(panel_embed("🃏 ポーカー｜ショーダウン", &lines.join("\n")))
                .components(vec![])
                .remove_all_attachments()
                .new_attachment(board_attachment(png, SHOWDOWN_FILE)),
        )
        .await;
    t.hands_played += 1;
}

/// 継続確認（元: _continue_phase）。続けるなら true。
async fn continue_phase(ctx: Context<'_>, t: &mut Table, panel: &mut Message) -> bool {
    let http = ctx.serenity_context().http.clone();
    let shard = ctx.serenity_context().shard.clone();
    t.phase = "continue";
    t.ready.clear();
    edit_panel(
        &http,
        panel,
        "🃏 ポーカー｜次のハンド",
        &continue_body(t),
        continue_components(),
    )
    .await;
    let mut stream = panel.await_component_interactions(&shard).stream();
    let deadline = std::time::Instant::now() + Duration::from_secs(CONTINUE_SECONDS);
    while std::time::Instant::now() < deadline {
        if t.close_requested {
            return false;
        }
        let can_play: Vec<u64> = t
            .players
            .iter()
            .cloned()
            .filter(|uid| t.stack_of(*uid) >= ANTE)
            .collect();
        if can_play.len() >= 2 && can_play.iter().all(|uid| t.ready.contains(uid)) {
            return true;
        }
        if let Ok(Some(interaction)) =
            tokio::time::timeout(Duration::from_secs(1), stream.next()).await
        {
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "poker:buyin" => {
                    let amount = super::board::select_value(&interaction)
                        .and_then(|v| v.parse::<i64>().ok())
                        .unwrap_or(0);
                    let (_, message) = buy_in(ctx.data(), t, uid, amount);
                    let _ = respond_ephemeral(ctx.serenity_context(), &interaction, &message).await;
                }
                "poker:next" => {
                    if !t.players.contains(&uid) {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "このテーブルに参加していません。",
                        )
                        .await;
                    } else if t.stack_of(uid) < ANTE {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "スタックがアンティ未満です。リバイインするか退出してください。",
                        )
                        .await;
                    } else {
                        t.ready.insert(uid);
                        let _ =
                            super::board::defer_update(ctx.serenity_context(), &interaction).await;
                    }
                }
                "poker:leave_table" => {
                    if !t.players.contains(&uid) {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "このテーブルに参加していません。",
                        )
                        .await;
                    } else if cash_out(ctx.data(), t, uid) {
                        t.players.retain(|p| *p != uid);
                        t.ready.remove(&uid);
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "精算して退出しました。",
                        )
                        .await;
                    } else {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "精算に失敗しました。時間をおいてもう一度お試しください。",
                        )
                        .await;
                    }
                }
                "poker:close" => {
                    if uid != t.host_id {
                        let _ = respond_ephemeral(
                            ctx.serenity_context(),
                            &interaction,
                            "閉じられるのは募集主だけです。",
                        )
                        .await;
                    } else {
                        t.close_requested = true;
                        let _ =
                            super::board::defer_update(ctx.serenity_context(), &interaction).await;
                    }
                }
                _ => {
                    let _ = super::board::defer_update(ctx.serenity_context(), &interaction).await;
                }
            }
            edit_panel(
                &http,
                panel,
                "🃏 ポーカー｜次のハンド",
                &continue_body(t),
                continue_components(),
            )
            .await;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// コマンド本体
// ---------------------------------------------------------------------------

/// ポーカー（5カードドロー、コインでバイイン）
#[poise::command(slash_command, rename = "poker")]
pub async fn poker(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let channel_id = ctx.channel_id().get();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    refund_orphaned(data);
    let occupied = {
        let mut active = data.poker_active_channels.lock().unwrap();
        if active.contains(&channel_id) {
            true
        } else {
            active.insert(channel_id);
            false
        }
    };
    if occupied {
        ctx.say("このチャンネルではすでにポーカーが進行中です。")
            .await?;
        return Ok(());
    }
    let result = run_table(ctx, channel_id, guild_id).await;
    data.poker_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

async fn run_table(ctx: Context<'_>, channel_id: u64, guild_id: u64) -> Result<(), Error> {
    let http = ctx.serenity_context().http.clone();
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let note =
        |_: &[LobbyMember]| "参加は無料です（バイインは次の画面で各自が行います）。".to_string();
    let (outcome, _msg) = run_lobby(
        ctx.serenity_context(),
        &ctx.serenity_context().shard,
        serenity::ChannelId::new(channel_id),
        host.clone(),
        "🃏 ポーカー｜参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &|_| None,
    )
    .await?;
    if outcome.cancelled || outcome.members.len() < 2 {
        ctx.channel_id()
            .say(
                &http,
                "参加者が2人集まらなかったため、ポーカーは中止しました。",
            )
            .await?;
        return Ok(());
    }
    let mut t = Table {
        channel_id,
        guild_id,
        host_id: host.user_id,
        players: outcome.members.iter().map(|m| m.user_id).collect(),
        names: outcome
            .members
            .iter()
            .map(|m| (m.user_id, m.name.clone()))
            .collect(),
        stacks: HashMap::new(),
        hands: HashMap::new(),
        deck: Vec::new(),
        submitted: HashSet::new(),
        leaving: HashSet::new(),
        ready: HashSet::new(),
        start_requested: false,
        close_requested: false,
        hands_played: 0,
        phase: "buyin",
    };
    let mut panel = ctx
        .channel_id()
        .send_message(
            &http,
            CreateMessage::new()
                .embed(panel_embed("🃏 ポーカー｜バイイン", &buyin_body(&t)))
                .components(buyin_components()),
        )
        .await?;
    buyin_phase(ctx, &mut t, &mut panel).await;
    // バイインしなかった人はテーブルから外れる。
    let stacks_snapshot = t.stacks.clone();
    t.players
        .retain(|uid| stacks_snapshot.get(&(*uid as i64)).copied().unwrap_or(0) > 0);
    if t.players.len() < 2 {
        let mut lines = vec![
            "バイインした人が2人未満のため、テーブルを解散します。チップはコインに精算しました。"
                .to_string(),
        ];
        for uid in t.players.clone() {
            let amount = t.stack_of(uid);
            let name = t.names.get(&uid).cloned().unwrap_or_default();
            if cash_out(ctx.data(), &mut t, uid) {
                lines.push(format!("{name}: {} AGO を返金", fmt_thousands(amount)));
            }
        }
        let _ = panel
            .edit(
                &http,
                EditMessage::new()
                    .embed(panel_embed("🃏 ポーカー｜解散", &lines.join("\n")))
                    .components(vec![]),
            )
            .await;
        return Ok(());
    }
    // ハンドを繰り返す。
    loop {
        if t.players.len() < 2 {
            break;
        }
        let can_play = t
            .players
            .iter()
            .filter(|uid| t.stack_of(**uid) >= ANTE)
            .count();
        if can_play < 2 {
            break;
        }
        t.phase = "hand";
        t.leaving.clear();
        run_hand(ctx, &mut t, &mut panel).await;
        // 退出希望者を精算して外す。
        for uid in t.leaving.clone() {
            let uid_u = uid as u64;
            if t.players.contains(&uid_u) && cash_out(ctx.data(), &mut t, uid_u) {
                t.players.retain(|p| *p != uid_u);
            }
        }
        if t.players.len() < 2 {
            break;
        }
        if !continue_phase(ctx, &mut t, &mut panel).await {
            break;
        }
    }
    // テーブルを閉じる（全員精算）。
    let mut lines = vec![format!(
        "テーブルを閉じました（{} ハンド実施）。",
        t.hands_played
    )];
    for uid in t.players.clone() {
        let amount = t.stack_of(uid);
        let name = t.names.get(&uid).cloned().unwrap_or_default();
        if amount > 0 {
            if cash_out(ctx.data(), &mut t, uid) {
                lines.push(format!("{name}: {} AGO を精算", fmt_thousands(amount)));
            } else {
                lines.push(format!(
                    "{name}: 精算に失敗しました（{} チップは台帳に保持）",
                    fmt_thousands(amount)
                ));
            }
        }
    }
    ctx.channel_id().say(&http, lines.join("\n")).await?;
    let _ = panel
        .edit(
            &http,
            EditMessage::new()
                .embed(panel_embed("🃏 ポーカー｜終了", "おつかれさまでした。"))
                .components(vec![]),
        )
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custody_json_roundtrip_filters_invalid() {
        let text = r#"{"123": {"456": 500, "789": 0, "x": 10}, "abc": {"1": 5}, "9": {}}"#;
        let entries = ChipCustodyStore::from_json_text(text);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[&123][&456], 500);
    }

    #[test]
    fn custody_store_set_and_entries() {
        let path = std::env::temp_dir().join(format!(
            "agobot-poker-custody-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut store = ChipCustodyStore::load_from(path.clone());
        store.set(10, 20, 300);
        store.set(10, 21, 100);
        store.set(10, 20, 0);
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[&10][&21], 100);
        assert!(!entries[&10].contains_key(&20));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn showdown_png_renders() {
        let rows = vec![(
            "Aさん（フラッシュ）".to_string(),
            vec![
                "A♠".to_string(),
                "K♠".to_string(),
                "Q♠".to_string(),
                "J♠".to_string(),
                "9♠".to_string(),
            ],
        )];
        let png = render_showdown(&rows, None);
        assert_eq!(&png[..4], b"\x89PNG");
    }
}
