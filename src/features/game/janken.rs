//! じゃんけんの Discord 配線。
//! 元: core/game/janken/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, wager)` が呼ばれ、
//! 募集ロビー（30秒）→ 賭け金徴収 → 手ボタン（20秒・本人だけ見える応答）
//! → 一斉公開を繰り返し、最後の 1 人が勝者になる。ここでは
//! `/janken` スラッシュコマンド（wager 引数つき）から同じ進行を行う。
//!
//! TODO(実バックエンド):
//! - 残高の実ストアは WalletCog（Supabase users テーブル）。現在は
//!   features::game::wallet::LocalWallet で代替（wallet.rs の TODO 参照）。
//! - 起動時（on_ready）の預かり金返金は、poise の setup 時点では対局が
//!   無いことの保証が無いため、Python 版も呼んでいる start_recruit 先頭の
//!   遅延実行で代替している（初回のみ）。
//! - パネルは Components V2（GamePanelView）の代替として Embed で送る
//!   （gauge 配線と同じ方針）。表示文面は Python 版どおり。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::Rng;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, Message,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::janken::{judge, Hand};
use crate::logic::general::wallet::ChangeOutcome;
use crate::logic::support::common::Json;
use crate::logic::support::emojis::CROCK;
use crate::logic::support::messages::recruit_join_prompt;
use crate::shared::json_store::{DirtyFlush, JsonStore};

use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};
use super::{current_month_key, data_file, mentions, prison_block};

pub const GAME_ID: &str = "janken";
/// 募集時間（秒、Python 版 RECRUIT_SECONDS）。
pub const RECRUIT_SECONDS: u64 = 30;
/// 手を選ぶ時間（秒、Python 版 HAND_SECONDS）。
pub const HAND_SECONDS: u64 = 20;
/// 最大人数（Python 版 MAX_PLAYERS）。
pub const MAX_PLAYERS: usize = 10;
/// あいこの上限回数（Python 版 MAX_ROUNDS）。
pub const MAX_ROUNDS: u32 = 20;
/// Bot の参加者 ID（Python 版 BOT_ID）。
pub const BOT_ID: u64 = 0;
/// 賭け金の上限（Python 版 start_recruit の min(wager, 500)）。
pub const MAX_WAGER: i64 = 500;

// ---------------------------------------------------------------------------
// 純粋ヘルパー
// ---------------------------------------------------------------------------

/// 参加者の表示名（Python 版 JankenGame.name: Bot は "Bot"、他はメンション）。
pub fn name_of(uid: u64) -> String {
    if uid == BOT_ID {
        "Bot".to_string()
    } else {
        format!("<@{uid}>")
    }
}

/// ロビー本文（Python 版 JoinView の note ＋ 参加者列）。
pub fn lobby_note(host_id: u64, wager: i64, members: &[LobbyMember]) -> String {
    let mut note = format!(
        "<@{host_id}> さんが募集中です。\n{}\n",
        recruit_join_prompt(RECRUIT_SECONDS as i64)
    );
    if wager > 0 {
        note += &format!("勝敗コイン: 1人 {wager} AGO（勝者へ配分）\n");
    }
    note += "だれも来なければ Bot が相手をします。\n";
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    note += &format!("参加者（{}名）: {}", members.len(), mentions(&ids));
    note
}

/// 1 回分の公開結果（Python 版 play_round の後半）。
pub struct RoundOutcome {
    /// 次の回に残る人（空なら全員時間切れで終了）。
    pub alive: Vec<u64>,
    /// 結果の 1 行（経過ログにも入る）。
    pub result: String,
    /// 公開パネルの本文（各人の手＋時間切れ行）。
    pub shown: String,
}

/// 手の公開と勝ち残りの決定。choices は出した順（Bot が先頭）。
pub fn resolve_round(alive: &[u64], choices: &[(u64, Hand)]) -> RoundOutcome {
    let chosen: HashSet<u64> = choices.iter().map(|(u, _)| *u).collect();
    let missing: Vec<u64> = alive
        .iter()
        .copied()
        .filter(|u| !chosen.contains(u))
        .collect();
    let mut shown = if choices.is_empty() {
        "（だれも出しませんでした）".to_string()
    } else {
        choices
            .iter()
            .map(|(u, h)| format!("{}: {}", name_of(*u), h.label()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if !missing.is_empty() {
        let lines = missing
            .iter()
            .map(|u| format!("{}: {CROCK} 時間切れ（負け）", name_of(*u)))
            .collect::<Vec<_>>()
            .join("\n");
        shown = format!("{shown}\n{lines}");
    }
    if choices.is_empty() {
        return RoundOutcome {
            alive: Vec::new(),
            result: "全員時間切れのため終了です。".to_string(),
            shown,
        };
    }
    if choices.len() == 1 {
        let only = choices[0].0;
        return RoundOutcome {
            alive: vec![only],
            result: format!("{} さんだけが手を出しました。", name_of(only)),
            shown,
        };
    }
    let map: HashMap<u64, Hand> = choices.iter().copied().collect();
    let won = judge(&map);
    if !won.is_empty() {
        // Python 版は choices の辞書順（出した順）で勝者を並べる。
        let ordered: Vec<u64> = choices
            .iter()
            .map(|(u, _)| *u)
            .filter(|u| won.contains(u))
            .collect();
        let names = ordered
            .iter()
            .map(|u| name_of(*u))
            .collect::<Vec<_>>()
            .join("、");
        return RoundOutcome {
            alive: ordered,
            result: format!("勝ち: {names}"),
            shown,
        };
    }
    RoundOutcome {
        alive: choices.iter().map(|(u, _)| *u).collect(),
        result: if missing.is_empty() {
            "あいこ！ もう一度。".to_string()
        } else {
            "あいこ！ 出した人でもう一度。".to_string()
        },
        shown,
    }
}

/// 終了パネルの見出し（Python 版 finish の勝者テキスト）。
pub fn finish_headline(winners: &[u64], vs_bot: bool, round: u32, alive: &[u64]) -> String {
    if !winners.is_empty() {
        let mut text = format!("🏆 勝者: {}", name_of(winners[0]));
        if vs_bot {
            text += "（Bot 戦はランキングに数えません）";
        }
        return text;
    }
    if round < MAX_ROUNDS || alive.is_empty() {
        "勝者なし".to_string()
    } else {
        format!("{MAX_ROUNDS}回あいこが続いたので引き分けです。")
    }
}

/// 終了パネルの賭け金行（Python 版 finish の wager 行）。
pub fn wager_line(wager: i64, has_winners: bool) -> String {
    if has_winners {
        format!("勝敗コイン: 各人 {wager} AGO を預かり、勝者へ配分しました。")
    } else {
        "勝敗コイン: 勝者がいないため、預かり分は参加者へ返金しました。".to_string()
    }
}

/// 末尾 n 文字（Python 版 `text[-n:]`）。
fn tail_chars(text: &str, n: usize) -> String {
    let count = text.chars().count();
    if count <= n {
        return text.to_string();
    }
    text.chars().skip(count - n).collect()
}

fn panel(title: &str, body: &str) -> CreateEmbed {
    CreateEmbed::new().title(title).description(body)
}

// ---------------------------------------------------------------------------
// 賭け金預かり台帳（元: EscrowLedger）
// ---------------------------------------------------------------------------

/// 台帳の保存先（Python 版 escrow_path: 環境変数 JANKEN_ESCROW_PATH 優先）。
pub fn escrow_path() -> PathBuf {
    match std::env::var_os("JANKEN_ESCROW_PATH") {
        Some(path) => PathBuf::from(path),
        None => data_file("janken_escrow.json"),
    }
}

/// 台帳の 1 チャンネル分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscrowEntry {
    pub guild_id: u64,
    pub wager: i64,
    pub users: Vec<u64>,
}

fn json_int(value: &Json) -> i64 {
    match value {
        Json::Int(v) => *v,
        Json::Num(v) => *v as i64,
        _ => 0,
    }
}

fn as_obj(value: &Json) -> Option<&Vec<(String, Json)>> {
    match value {
        Json::Obj(pairs) => Some(pairs),
        _ => None,
    }
}

/// チャンネル単位で預かっている賭け金の台帳。金額が動くたびに書き出す。
/// 保存形式は Python 版どおり
/// `{channel_id: {"guild_id": int, "wager": int, "users": [user_id]}}`。
pub struct EscrowLedger {
    store: JsonStore,
}

impl EscrowLedger {
    pub fn load() -> Self {
        Self::load_from(escrow_path())
    }

    pub fn load_from(path: PathBuf) -> Self {
        // 台帳は金額が動くたびに書き出す（Python 版 _save は毎回）。
        let mut store = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        // Python 版 __init__ の掃除: 壊れたエントリは落とし、数値は int 化する。
        store.update(|root| {
            if let Json::Obj(pairs) = root {
                let mut cleaned: Vec<(String, Json)> = Vec::new();
                for (key, entry) in pairs.drain(..) {
                    let Some(obj) = as_obj(&entry) else {
                        continue;
                    };
                    let get = |k: &str| obj.iter().find(|(name, _)| name == k).map(|(_, v)| v);
                    let wager = get("wager").map(json_int).unwrap_or(0);
                    let users: Vec<i64> = match get("users") {
                        Some(Json::Arr(items)) => {
                            items.iter().map(json_int).filter(|u| *u > 0).collect()
                        }
                        _ => Vec::new(),
                    };
                    if wager <= 0 || users.is_empty() {
                        continue;
                    }
                    let guild_id = get("guild_id").map(json_int).unwrap_or(0);
                    cleaned.push((
                        key,
                        Json::Obj(vec![
                            ("guild_id".to_string(), Json::Int(guild_id)),
                            ("wager".to_string(), Json::Int(wager)),
                            (
                                "users".to_string(),
                                Json::Arr(users.into_iter().map(Json::Int).collect()),
                            ),
                        ]),
                    ));
                }
                *pairs = cleaned;
            }
        });
        Self { store }
    }

    /// 1 人分の徴収を記録する（残高減算の成功直後に呼ぶ）。
    pub fn record(&mut self, channel_id: u64, guild_id: u64, wager: i64, user_id: u64) {
        if wager <= 0 {
            return;
        }
        let key = channel_id.to_string();
        self.store.update(|root| {
            if !matches!(root, Json::Obj(_)) {
                *root = Json::Obj(Vec::new());
            }
            let Json::Obj(pairs) = root else { return };
            let pos = pairs.iter().position(|(k, _)| *k == key);
            let entry = match pos {
                Some(i) => &mut pairs[i].1,
                None => {
                    pairs.push((
                        key.clone(),
                        Json::Obj(vec![
                            ("guild_id".to_string(), Json::Int(guild_id as i64)),
                            ("wager".to_string(), Json::Int(wager)),
                            ("users".to_string(), Json::Arr(Vec::new())),
                        ]),
                    ));
                    let last = pairs.len() - 1;
                    &mut pairs[last].1
                }
            };
            if !matches!(entry, Json::Obj(_)) {
                *entry = Json::Obj(Vec::new());
            }
            let Json::Obj(fields) = entry else { return };
            set_int_field(fields, "guild_id", guild_id as i64);
            set_int_field(fields, "wager", wager);
            let users = ensure_arr_field(fields, "users");
            if !users.iter().any(|u| json_int(u) == user_id as i64) {
                users.push(Json::Int(user_id as i64));
            }
        });
        self.store.flush();
    }

    /// 1 人分の預かりを消し込む（返金が成功した分だけ呼ぶ）。
    pub fn remove_user(&mut self, channel_id: u64, user_id: u64) {
        let key = channel_id.to_string();
        let mut changed = false;
        self.store.update(|root| {
            let Json::Obj(pairs) = root else { return };
            let Some(pos) = pairs.iter().position(|(k, _)| *k == key) else {
                return;
            };
            if let Json::Obj(fields) = &mut pairs[pos].1 {
                if let Some((_, Json::Arr(users))) = fields.iter_mut().find(|(k, _)| k == "users") {
                    let before = users.len();
                    users.retain(|u| json_int(u) != user_id as i64);
                    changed = users.len() != before;
                    if users.is_empty() {
                        // 空になったチャンネルは台帳から落とす（下で処理）。
                    }
                }
            }
            let empty = matches!(&pairs[pos].1, Json::Obj(fields)
                if fields.iter().find(|(k, _)| k == "users")
                    .is_some_and(|(_, v)| matches!(v, Json::Arr(a) if a.is_empty())));
            if empty {
                pairs.remove(pos);
                changed = true;
            }
        });
        if changed {
            self.store.flush();
        }
    }

    /// チャンネル分の預かりを全て消し込む（精算完了時）。
    pub fn clear_channel(&mut self, channel_id: u64) {
        let key = channel_id.to_string();
        let mut changed = false;
        self.store.update(|root| {
            if let Json::Obj(pairs) = root {
                let before = pairs.len();
                pairs.retain(|(k, _)| *k != key);
                changed = pairs.len() != before;
            }
        });
        if changed {
            self.store.flush();
        }
    }

    /// 台帳の写し（channel_id → エントリ）。預かりが残っている分だけ。
    pub fn entries(&self) -> Vec<(u64, EscrowEntry)> {
        let mut out = Vec::new();
        if let Json::Obj(pairs) = self.store.state() {
            for (key, entry) in pairs {
                let Ok(channel_id) = key.parse::<u64>() else {
                    continue;
                };
                let Some(obj) = as_obj(entry) else {
                    continue;
                };
                let get = |k: &str| obj.iter().find(|(name, _)| name == k).map(|(_, v)| v);
                let users: Vec<u64> = match get("users") {
                    Some(Json::Arr(items)) => items
                        .iter()
                        .map(json_int)
                        .filter(|u| *u > 0)
                        .map(|u| u as u64)
                        .collect(),
                    _ => Vec::new(),
                };
                if users.is_empty() {
                    continue;
                }
                out.push((
                    channel_id,
                    EscrowEntry {
                        guild_id: get("guild_id").map(json_int).unwrap_or(0) as u64,
                        wager: get("wager").map(json_int).unwrap_or(0),
                        users,
                    },
                ));
            }
        }
        out
    }
}

fn set_int_field(fields: &mut Vec<(String, Json)>, key: &str, value: i64) {
    if let Some((_, v)) = fields.iter_mut().find(|(k, _)| k == key) {
        *v = Json::Int(value);
    } else {
        fields.push((key.to_string(), Json::Int(value)));
    }
}

fn ensure_arr_field<'a>(fields: &'a mut Vec<(String, Json)>, key: &str) -> &'a mut Vec<Json> {
    let pos = match fields.iter().position(|(k, _)| k == key) {
        Some(i) => i,
        None => {
            fields.push((key.to_string(), Json::Arr(Vec::new())));
            fields.len() - 1
        }
    };
    if !matches!(fields[pos].1, Json::Arr(_)) {
        fields[pos].1 = Json::Arr(Vec::new());
    }
    match &mut fields[pos].1 {
        Json::Arr(items) => items,
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------------------
// コイン移動（escrow の徴収・配分・返金）
// ---------------------------------------------------------------------------

/// 起動時: 前回の未精算の預かり金を台帳から全額返金する（初回のみ）。
/// Python 版は on_ready でも呼ぶが、ここでは start_recruit 先頭の
/// 遅延実行に寄せる（Python 版も start_recruit で呼んでいる）。
fn refund_orphaned(data: &Data) {
    use std::sync::atomic::Ordering;
    if data.janken_refunded.swap(true, Ordering::SeqCst) {
        return;
    }
    let live: HashSet<u64> = data.janken_active_channels.lock().unwrap().clone();
    let entries = data.janken_escrow.lock().unwrap().entries();
    for (channel_id, entry) in entries {
        if live.contains(&channel_id) {
            continue;
        }
        for uid in entry.users {
            // 起動時返金はユーザー操作ではないため、逮捕中チェック等の
            // マネー系ブロックの対象外（Python 版どおり）。
            if matches!(
                data.wallet.change_balance(uid, entry.wager, false),
                ChangeOutcome::Updated(_)
            ) {
                data.janken_escrow
                    .lock()
                    .unwrap()
                    .remove_user(channel_id, uid);
                tracing::info!(
                    "janken: 未精算の預かり金を返金しました user={uid} amount={}",
                    entry.wager
                );
            } else {
                tracing::error!(
                    "janken: 未精算の預かり金の返金に失敗しました。手動対応が必要です user={uid} amount={}",
                    entry.wager
                );
            }
        }
    }
}

/// 賭け金の徴収。全員分を引けたら預かり一覧を返す。
/// 途中で失敗したら、引けた分を返金して None（台帳は返金できた分だけ消す）。
fn collect_wagers(
    data: &Data,
    channel_id: u64,
    guild_id: u64,
    players: &[u64],
    wager: i64,
) -> Option<Vec<u64>> {
    // 二層防御 (E-7): 募集後に逮捕された参加者がいても、徴収前に
    // 全員分を再チェックする（誰からも引く前に止める）。
    for &uid in players {
        if uid != BOT_ID && prison_block(data, uid).is_some() {
            return None;
        }
    }
    let mut debited: Vec<u64> = Vec::new();
    for &uid in players {
        if uid == BOT_ID {
            continue;
        }
        if matches!(
            data.wallet.change_balance(uid, -wager, true),
            ChangeOutcome::Updated(_)
        ) {
            // 減算が確定した直後に台帳へ記録する（Python 版と同じ順序）。
            data.janken_escrow
                .lock()
                .unwrap()
                .record(channel_id, guild_id, wager, uid);
            debited.push(uid);
        } else {
            for &paid in &debited {
                if matches!(
                    data.wallet.change_balance(paid, wager, false),
                    ChangeOutcome::Updated(_)
                ) {
                    data.janken_escrow
                        .lock()
                        .unwrap()
                        .remove_user(channel_id, paid);
                } else {
                    // 巻き戻しに失敗した分は台帳に残し、起動時返金で戻す。
                    tracing::error!(
                        "janken: 徴収の巻き戻し返金に失敗しました。台帳に残し再起動時に返金します user={paid} amount={wager}"
                    );
                }
            }
            return None;
        }
    }
    Some(debited)
}

/// 勝者への配分。勝者が預かり対象に居なければ全員へ返金する。
/// 途中で失敗したら台帳を残して止める（二重配分を避ける）。
fn pay_winners(data: &Data, channel_id: u64, wager: i64, escrow: &[u64], winners: &[u64]) {
    if escrow.is_empty() {
        return;
    }
    let prize = escrow.len() as i64 * wager;
    let mut recipients: Vec<u64> = winners
        .iter()
        .copied()
        .filter(|u| escrow.contains(u))
        .collect();
    if recipients.is_empty() {
        recipients = escrow.to_vec();
    }
    let n = recipients.len() as i64;
    let each = prize / n;
    let remainder = prize % n;
    for (index, uid) in recipients.iter().enumerate() {
        let amount = each + if (index as i64) < remainder { 1 } else { 0 };
        if !matches!(
            data.wallet.change_balance(*uid, amount, false),
            ChangeOutcome::Updated(_)
        ) {
            tracing::error!("janken: 精算に失敗しました。台帳に残します channel={channel_id}");
            return;
        }
    }
    data.janken_escrow.lock().unwrap().clear_channel(channel_id);
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// じゃんけんの募集と対戦を進行します（元: Janken.start_recruit）
#[poise::command(slash_command, rename = "janken")]
pub async fn janken(
    ctx: Context<'_>,
    #[description = "賭け金（1人あたり 0〜500 AGO、0 なら賭けなし）"] wager: Option<i64>,
) -> Result<(), Error> {
    start_from_hub(ctx, wager.unwrap_or(0).clamp(0, MAX_WAGER)).await
}

/// ハブからの開始（元: Janken.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>, wager: i64) -> Result<(), Error> {
    let data = ctx.data();
    refund_orphaned(data);
    // 賭け金ありの募集開始はマネー系操作 (E-7): 逮捕中は拒否する。
    if wager > 0 {
        if let Some(blocked) = prison_block(data, ctx.author().id.get()) {
            ctx.send(
                poise::CreateReply::default()
                    .content(blocked)
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    }
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = data.janken_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にじゃんけんが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx, wager).await;
    data.janken_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

/// 募集 → 対戦の流れ（start_recruit の本体）。
async fn run_recruit(ctx: Context<'_>, wager: i64) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let data = ctx.data();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let note = move |members: &[LobbyMember]| lobby_note(host_id, wager, members);
    // 賭け金ありの対局はマネー系操作 (E-7): 逮捕中の参加を拒否する。
    let join_hook = |uid: u64| {
        if wager > 0 {
            prison_block(data, uid)
        } else {
            None
        }
    };
    let (outcome, lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "じゃんけん 参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &join_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let players: Vec<u64> = outcome.members.iter().map(|m| m.user_id).collect();
    run_game(ctx, channel_id, guild_id, players, wager, lobby_msg).await
}

/// 対戦の進行（元: Janken.run_game）。
#[allow(clippy::too_many_arguments)]
async fn run_game(
    ctx: Context<'_>,
    channel_id: ChannelId,
    guild_id: u64,
    mut players: Vec<u64>,
    wager: i64,
    lobby_msg: Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let data = ctx.data();
    if players.len() < 2 {
        players.push(BOT_ID);
    }
    let mut escrow: Vec<u64> = Vec::new();
    if wager > 0 {
        match collect_wagers(data, channel_id.get(), guild_id, &players, wager) {
            Some(debited) => escrow = debited,
            None => {
                let _ = lobby_msg.delete(http).await;
                channel_id
                    .send_message(
                        http,
                        CreateMessage::new().embed(panel(
                            "じゃんけん",
                            "コインを賭けたじゃんけんを開始できませんでした（残高不足または更新エラー）。賭けコインは全額返金しました。",
                        )),
                    )
                    .await?;
                return Ok(());
            }
        }
    }
    let _ = lobby_msg.delete(http).await;
    let names = players
        .iter()
        .map(|&u| name_of(u))
        .collect::<Vec<_>>()
        .join("、");
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(panel("じゃんけん スタート！", &format!("参加者: {names}"))),
        )
        .await?;

    let mut alive = players.clone();
    let mut log: Vec<String> = Vec::new();
    let mut last_reveal: Option<Message> = None;
    let mut round = 0u32;
    while alive.len() > 1 && round < MAX_ROUNDS {
        round += 1;
        let outcome = play_round(ctx, channel_id, &alive, round, &mut last_reveal).await?;
        log.push(format!("第{round}回: {}", outcome.result));
        alive = outcome.alive;
    }
    let winners = if alive.len() == 1 {
        alive.clone()
    } else {
        Vec::new()
    };
    finish(
        ctx,
        channel_id,
        guild_id,
        &players,
        wager,
        &escrow,
        &winners,
        round,
        &alive,
        &log,
        last_reveal,
    )
    .await
}

/// 手を選ぶ 1 回分（元: Janken.play_round）。
async fn play_round(
    ctx: Context<'_>,
    channel_id: ChannelId,
    alive: &[u64],
    round: u32,
    last_reveal: &mut Option<Message>,
) -> Result<RoundOutcome, Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let mut choices: Vec<(u64, Hand)> = Vec::new();
    if alive.contains(&BOT_ID) {
        // Bot の手はランダム（Python 版 auto_hand）。await を跨がない範囲で引く。
        let hand = {
            let mut rng = rand::thread_rng();
            Hand::ALL[rng.gen_range(0..Hand::ALL.len())]
        };
        choices.push((BOT_ID, hand));
    }
    let names = alive
        .iter()
        .map(|&u| name_of(u))
        .collect::<Vec<_>>()
        .join("、");
    let panel_msg = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel(
                    &format!("第{round}回 じゃん けん…"),
                    &format!(
                        "{names}\n{HAND_SECONDS}秒以内に下のボタンで手を選んでください（ほかの人には見えません）。"
                    ),
                ))
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("janken:rock")
                        .label(Hand::Rock.label())
                        .style(ButtonStyle::Primary),
                    CreateButton::new("janken:scissors")
                        .label(Hand::Scissors.label())
                        .style(ButtonStyle::Primary),
                    CreateButton::new("janken:paper")
                        .label(Hand::Paper.label())
                        .style(ButtonStyle::Primary),
                ])]),
        )
        .await?;
    {
        use poise::futures_util::StreamExt;
        let mut stream = Box::pin(
            panel_msg
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(HAND_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let hand = match interaction.data.custom_id.as_str() {
                "janken:rock" => Hand::Rock,
                "janken:scissors" => Hand::Scissors,
                "janken:paper" => Hand::Paper,
                _ => continue,
            };
            let uid = interaction.user.id.get();
            if !alive.contains(&uid) || uid == BOT_ID {
                respond_ephemeral(http, &interaction, "いまは手を出せません。").await?;
                continue;
            }
            if let Some(slot) = choices.iter_mut().find(|(u, _)| *u == uid) {
                slot.1 = hand;
            } else {
                choices.push((uid, hand));
            }
            respond_ephemeral(
                http,
                &interaction,
                &format!("{} を出しました（公開まで変えられます）。", hand.label()),
            )
            .await?;
            let humans_done = alive
                .iter()
                .filter(|&&u| u != BOT_ID)
                .all(|u| choices.iter().any(|(c, _)| c == u));
            if humans_done {
                break;
            }
        }
    }
    let _ = panel_msg.delete(http).await;

    let outcome = resolve_round(alive, &choices);
    // 公開表示は常に最新の 1 通だけ残す（Python 版 last_reveal の削除）。
    if let Some(old) = last_reveal.take() {
        let _ = old.delete(http).await;
    }
    let reveal = channel_id
        .send_message(
            http,
            CreateMessage::new().embed(panel(
                "ぽん！",
                &format!("{}\n\n**{}**", outcome.shown, outcome.result),
            )),
        )
        .await?;
    *last_reveal = Some(reveal);
    Ok(outcome)
}

/// 終了処理（元: Janken.finish）。
#[allow(clippy::too_many_arguments)]
async fn finish(
    ctx: Context<'_>,
    channel_id: ChannelId,
    guild_id: u64,
    players: &[u64],
    wager: i64,
    escrow: &[u64],
    winners: &[u64],
    round: u32,
    alive: &[u64],
    log: &[String],
    last_reveal: Option<Message>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let data = ctx.data();
    pay_winners(data, channel_id.get(), wager, escrow, winners);
    // 勝利数の記録は人間 2 人以上の勝負のときだけ（Bot 戦は数えない）。
    let humans = players.iter().filter(|&&u| u != BOT_ID).count();
    if humans >= 2 {
        let month = current_month_key();
        let mut ranking = data.party_ranking.lock().unwrap();
        for &winner in winners {
            ranking.record_win(guild_id as i64, winner as i64, GAME_ID, &month);
        }
    }
    let vs_bot = players.contains(&BOT_ID);
    let headline = finish_headline(winners, vs_bot, round, alive);
    let joined = log.join("\n");
    let tail = tail_chars(&joined, 3900);
    let mut lines = vec![
        headline,
        String::new(),
        "経過:".to_string(),
        if tail.is_empty() {
            "（なし）".to_string()
        } else {
            tail
        },
    ];
    if wager > 0 {
        lines.push(String::new());
        lines.push(wager_line(wager, !winners.is_empty()));
    }
    if let Some(reveal) = last_reveal {
        let _ = reveal.delete(http).await;
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(panel("じゃんけん 終了", &lines.join("\n"))),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_ledger() -> (EscrowLedger, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-janken-escrow-test-{}-{n}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        (EscrowLedger::load_from(path.clone()), path)
    }

    #[test]
    fn resolve_round_win_and_draw() {
        // グーがチョキに勝つ。勝った手の人だけが残る。
        let out = resolve_round(&[1, 2], &[(1, Hand::Rock), (2, Hand::Scissors)]);
        assert_eq!(out.alive, vec![1]);
        assert_eq!(out.result, "勝ち: <@1>");
        assert!(out.shown.contains("<@1>: ✊ グー"));
        // あいこ（全員同じ）は出した人でもう一度。
        let out = resolve_round(&[1, 2], &[(1, Hand::Rock), (2, Hand::Rock)]);
        assert_eq!(out.alive, vec![1, 2]);
        assert_eq!(out.result, "あいこ！ もう一度。");
        // 3 種そろうとあいこ。
        let out = resolve_round(
            &[1, 2, 3],
            &[(1, Hand::Rock), (2, Hand::Scissors), (3, Hand::Paper)],
        );
        assert_eq!(out.alive, vec![1, 2, 3]);
        assert_eq!(out.result, "あいこ！ もう一度。");
    }

    #[test]
    fn resolve_round_timeouts() {
        // 全員時間切れ。
        let out = resolve_round(&[1, 2], &[]);
        assert!(out.alive.is_empty());
        assert_eq!(out.result, "全員時間切れのため終了です。");
        assert!(out.shown.starts_with("（だれも出しませんでした）"));
        assert!(out.shown.contains("時間切れ（負け）"));
        // 1 人だけ出した。
        let out = resolve_round(&[1, 2], &[(2, Hand::Paper)]);
        assert_eq!(out.alive, vec![2]);
        assert_eq!(out.result, "<@2> さんだけが手を出しました。");
        assert!(out.shown.contains("<@1>: <:crock:"));
        // あいこ＋時間切れあり。
        let out = resolve_round(&[1, 2, 3], &[(1, Hand::Rock), (2, Hand::Rock)]);
        assert_eq!(out.alive, vec![1, 2]);
        assert_eq!(out.result, "あいこ！ 出した人でもう一度。");
    }

    #[test]
    fn headline_cases() {
        assert_eq!(finish_headline(&[5], false, 3, &[5]), "🏆 勝者: <@5>");
        assert_eq!(
            finish_headline(&[5], true, 1, &[5]),
            "🏆 勝者: <@5>（Bot 戦はランキングに数えません）"
        );
        assert_eq!(finish_headline(&[], false, 3, &[]), "勝者なし");
        assert_eq!(
            finish_headline(&[], false, MAX_ROUNDS, &[1, 2]),
            "20回あいこが続いたので引き分けです。"
        );
        assert_eq!(
            wager_line(100, true),
            "勝敗コイン: 各人 100 AGO を預かり、勝者へ配分しました。"
        );
        assert_eq!(
            wager_line(100, false),
            "勝敗コイン: 勝者がいないため、預かり分は参加者へ返金しました。"
        );
    }

    #[test]
    fn lobby_note_includes_wager_line() {
        let members = vec![
            LobbyMember {
                user_id: 1,
                name: "host".into(),
            },
            LobbyMember {
                user_id: 2,
                name: "guest".into(),
            },
        ];
        let note = lobby_note(1, 100, &members);
        assert!(note.contains("<@1> さんが募集中です。"));
        assert!(note.contains("募集時間: 30秒"));
        assert!(note.contains("勝敗コイン: 1人 100 AGO（勝者へ配分）"));
        assert!(note.contains("参加者（2名）: <@1> <@2>"));
        let note = lobby_note(1, 0, &members);
        assert!(!note.contains("勝敗コイン"));
    }

    #[test]
    fn escrow_ledger_record_remove_clear() {
        let (mut ledger, path) = temp_ledger();
        ledger.record(10, 20, 100, 1);
        ledger.record(10, 20, 100, 2);
        ledger.record(10, 20, 100, 2); // 重複は入らない
        ledger.record(10, 20, 0, 3); // wager 0 は記録しない
        let entries = ledger.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, 10);
        assert_eq!(entries[0].1.guild_id, 20);
        assert_eq!(entries[0].1.wager, 100);
        assert_eq!(entries[0].1.users, vec![1, 2]);

        ledger.remove_user(10, 1);
        assert_eq!(ledger.entries()[0].1.users, vec![2]);
        ledger.remove_user(10, 2);
        assert!(ledger.entries().is_empty()); // 空になったら消える

        ledger.record(11, 20, 50, 9);
        ledger.clear_channel(11);
        assert!(ledger.entries().is_empty());

        // 保存形式が Python 版と同形で永続化される。
        ledger.record(12, 21, 30, 7);
        drop(ledger);
        let reopened = EscrowLedger::load_from(path.clone());
        let entries = reopened.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1.users, vec![7]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn escrow_ledger_drops_broken_entries_on_load() {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-janken-escrow-test-{}-{n}.json",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"{"1": {"guild_id": 2, "wager": 100, "users": [5, 0, -3]},
                "2": {"guild_id": 2, "wager": 0, "users": [5]},
                "3": {"guild_id": 2, "wager": 100, "users": []},
                "4": "broken"}"#,
        )
        .unwrap();
        let ledger = EscrowLedger::load_from(path.clone());
        let entries = ledger.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, 1);
        assert_eq!(entries[0].1.users, vec![5]); // 0 以下は Python 版どおり落とす
        let _ = std::fs::remove_file(path);
    }
}
