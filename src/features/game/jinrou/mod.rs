//! 人狼（AGO 人狼）の Discord 配線。
//! 元: core/game/jinrou/entry.py（JinrouCog）/ lifecycle.py（募集・発言制限・
//! 強制終了）/ views.py（設定・募集・役職確認・夜アクション・投票の各 View）/
//! gameloop.py（フェーズ進行）/ results.py（投票・追放・勝敗記録）/
//! ratings.py（Elo レート）/ jinrou_guide.py（役職・フェーズガイド）/
//! jinrou_review.py（振り返り表）
//!
//! 進行本体は flow.rs。状態はロジック側の JinrouGame のみを使い、配線側は
//! セッション索引・表示名・議長のスキップ合図・終了要求・振り返り記録・
//! レート台帳だけを持つ。
//!
//! 原本との主な差分（詳細は flow.rs 冒頭）:
//! - グローバル対局（他サーバーとのマッチング・Webhook 中継）は
//!   バッチ BY で配線済み。残る差分は flow.rs 冒頭に記載
//!   （再戦ボタンは発信チャンネルのコピーのみで待つ等）。
//! - AI 補完（ai_fill.py の LLM 席）と放置時の代打ち（autoplay.py）は
//!   ai_fill.rs / autoplay.rs で配線済み（生成は DeepAI Code 経由、
//!   代打ちは d1 エンドポイント経由）。
//! - レートは原本では Supabase の jinrou_ratings テーブル。ここでは
//!   data/jinrou_ratings.json に同じ項目（rating/wins/losses/games_played）
//!   で保持するローカル台帳で代替する。
//! - 役職確認の画像（Assets の役職 PNG）はバッチ BY で原本から
//!   取り込み済み。原本は MediaGallery、こちらは Embed の画像で表示する。
//! - 役職確認ボタンは原本では最初の議論パネルに差し替えられて消えるが、
//!   ここでは対局中ずっと使えるよう独立メッセージで残す（復旧時の原本の
//!   挙動はこちらに近い）。
//! - 対局スナップショットによる再起動復旧（jinrou_snapshot.py）は
//!   バッチ BY で snapshot.rs に配線済み（フェーズ境界のみ・
//!   グローバル対局は対象外、という原本仕様どおり）。

pub mod ai_fill;
pub mod autoplay;
pub mod flow;
pub mod snapshot;

pub use flow::{jinrou, start_from_hub, HubStart};

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ComponentInteraction, CreateAttachment, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateWebhook, ExecuteWebhook, Message,
};

use crate::features::{Data, Error};
use crate::logic::game::jinrou::{
    can_end_game, elo_change, help_role, is_wolf_side_role, surrender_winner_is_wolf, team_winners,
    JinrouGame, ELO_STARTING_RATING,
};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

use super::party;

pub const GAME_ID: &str = "jinrou";

/// 振り返り表の1節（元: jinrou_review の review エントリ）。
#[derive(Debug, Clone)]
pub struct ReviewEntry {
    /// "night" または "day"。
    pub kind: &'static str,
    pub number: u32,
    pub lines: Vec<String>,
}

/// 振り返り表の記録（元: jinrou_review の game.review / review_divines）。
#[derive(Debug, Default)]
pub struct ReviewLog {
    pub entries: Vec<ReviewEntry>,
    /// 占い結果の控え {占い師: (対象, 結果)}。夜の記録に使って消す。
    pub divines: HashMap<u64, (u64, &'static str)>,
}

/// チャンネルごとの人狼セッション（元: JinrouCog.games の値＋周辺状態）。
pub struct JinrouSession {
    /// ロジック側のゲーム状態。ロックは短時間だけ持ち、await を跨がない。
    pub game: Mutex<JinrouGame>,
    /// 参加者の表示名 {ユーザーID: 表示名}（元: Member.display_name）。
    pub names: Mutex<HashMap<u64, String>>,
    /// 議長の「スキップ」合図（元: chairman_skip_event）。
    pub chairman_skip: AtomicBool,
    /// ハブの「ゲームを終了」からの終了要求（要求したユーザー ID）。
    /// 実際の終了処理（投了の記録・最終開示）は対局ループ側が行う。
    /// force_end は Python 版どおり is_running も即座に倒すため、
    /// 各フェーズの stop() 判定で速やかに気付く。
    pub end_request: Mutex<Option<u64>>,
    /// 振り返り表の記録。
    pub review: Mutex<ReviewLog>,
    /// AI 補完の状態（トグル・AI 席・私的情報・公開ログ）。
    pub ai: Mutex<ai_fill::AiFillState>,
    /// 配信先チャンネル一覧（元: JinrouGame.channels。ローカル対局は
    /// 発信チャンネルのみ、グローバル対局は合流した全チャンネル）。
    pub channels: Mutex<Vec<u64>>,
    /// グローバル発言中継の Webhook キャッシュ {チャンネルID: Webhook}
    /// （元: JinrouCog.webhook_cache）。
    pub webhooks: Mutex<HashMap<u64, serenity::Webhook>>,
    pub guild_id: u64,
    pub channel_id: u64,
}

impl JinrouSession {
    pub fn new(guild_id: u64, channel_id: u64, host_id: u64) -> Self {
        let mut game = JinrouGame::new();
        game.is_running = true;
        game.host_id = Some(host_id);
        Self {
            game: Mutex::new(game),
            names: Mutex::new(HashMap::new()),
            chairman_skip: AtomicBool::new(false),
            end_request: Mutex::new(None),
            review: Mutex::new(ReviewLog::default()),
            ai: Mutex::new(ai_fill::AiFillState::default()),
            channels: Mutex::new(vec![channel_id]),
            webhooks: Mutex::new(HashMap::new()),
            guild_id,
            channel_id,
        }
    }

    /// ゲーム状態を短時間ロックして操作する。
    pub fn with_game<R>(&self, f: impl FnOnce(&mut JinrouGame) -> R) -> R {
        let mut game = self.game.lock().unwrap();
        f(&mut game)
    }

    /// 表示名（元: jinrou_review.name_of。参加者でなければ「不明」）。
    pub fn name_of(&self, user_id: u64) -> String {
        self.names
            .lock()
            .unwrap()
            .get(&user_id)
            .cloned()
            .unwrap_or_else(|| "不明".to_string())
    }

    pub fn set_name(&self, user_id: u64, name: String) {
        self.names.lock().unwrap().insert(user_id, name);
    }

    /// 終了要求が出ているか。
    pub fn end_requested(&self) -> bool {
        self.end_request.lock().unwrap().is_some()
    }
}

/// チャンネルのセッションを引く。
pub fn session_of(data: &Data, channel_id: u64) -> Option<Arc<JinrouSession>> {
    data.jinrou_sessions
        .lock()
        .unwrap()
        .get(&channel_id)
        .cloned()
}

/// 発言・ボタン操作の解決用にセッションを引く（元: JinrouCog.get_game）。
/// そのチャンネルのローカル対局を優先し、無ければ参加チャンネルに
/// そのチャンネルを含むグローバル対局を返す。
pub fn find_session(data: &Data, channel_id: u64) -> Option<Arc<JinrouSession>> {
    if let Some(session) = session_of(data, channel_id) {
        return Some(session);
    }
    let global = data.jinrou_global.lock().unwrap().clone()?;
    if global.channels.lock().unwrap().contains(&channel_id) {
        Some(global)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// 対局ループが Data から必要とする共有状態の束（バッチ BY）
// ---------------------------------------------------------------------------

/// 復旧タスクが所有権を持って対局を回せるよう、必要な Arc だけを
/// 束ねたもの。Data から `jinrou_deps` で作る。
#[derive(Clone)]
pub struct JinrouDeps {
    pub ai_clients: Arc<crate::features::general::ai_client::AiClients>,
    pub guild_settings: Arc<crate::features::support::GuildSettingsStore>,
    pub party_ranking: Arc<Mutex<crate::logic::game::hub::party_ranking::PartyRanking>>,
    pub ratings: Arc<Mutex<JinrouRatings>>,
    pub game_restore: Arc<Mutex<JsonStore>>,
    pub sessions: Arc<Mutex<HashMap<u64, Arc<JinrouSession>>>>,
    pub global: Arc<Mutex<Option<Arc<JinrouSession>>>>,
}

/// Data から対局ループ用の依存束を作る。
pub fn jinrou_deps(data: &Data) -> JinrouDeps {
    JinrouDeps {
        ai_clients: data.ai.clients.clone(),
        guild_settings: data.guild_settings.clone(),
        party_ranking: data.party_ranking.clone(),
        ratings: data.jinrou_ratings.clone(),
        game_restore: data.game_restore.clone(),
        sessions: data.jinrou_sessions.clone(),
        global: data.jinrou_global.clone(),
    }
}

// ---------------------------------------------------------------------------
// レート台帳（元: entry.py の get_player_rating / update_player_rating /
// get_top_ratings。保存先は Supabase から data/jinrou_ratings.json へ代替）
// ---------------------------------------------------------------------------

pub struct JinrouRatings {
    store: JsonStore,
}

impl JinrouRatings {
    pub fn load() -> Self {
        Self {
            store: JsonStore::load_with(
                super::data_file("jinrou_ratings.json"),
                DirtyFlush::new(1, Duration::from_secs(0)),
            ),
        }
    }

    fn entry(&self, user_id: u64) -> Option<&Vec<(String, Json)>> {
        let Json::Obj(players) = self.store.state() else {
            return None;
        };
        let key = user_id.to_string();
        players
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| match v {
                Json::Obj(fields) => Some(fields),
                _ => None,
            })
    }

    fn field_f64(&self, user_id: u64, field: &str) -> Option<f64> {
        self.entry(user_id)?
            .iter()
            .find(|(k, _)| k == field)
            .and_then(|(_, v)| match v {
                Json::Int(n) => Some(*n as f64),
                Json::Num(n) => Some(*n),
                _ => None,
            })
    }

    /// 現在のレート（未登録は初期値 1500。元: get_player_rating）。
    pub fn rating_of(&self, user_id: u64) -> f64 {
        self.field_f64(user_id, "rating")
            .unwrap_or(ELO_STARTING_RATING as f64)
    }

    /// レートと勝敗数を保存する（元: update_player_rating）。
    pub fn set_rating(&mut self, user_id: u64, rating: f64, won: Option<bool>) {
        let current = self.entry(user_id).cloned().unwrap_or_default();
        let get_i64 = |field: &str| -> i64 {
            current
                .iter()
                .find(|(k, _)| k == field)
                .and_then(|(_, v)| match v {
                    Json::Int(n) => Some(*n),
                    Json::Num(n) => Some(*n as i64),
                    _ => None,
                })
                .unwrap_or(0)
        };
        let mut fields: Vec<(String, Json)> = vec![("rating".to_string(), Json::Num(rating))];
        if let Some(won) = won {
            fields.push((
                "wins".to_string(),
                Json::Int(get_i64("wins") + i64::from(won)),
            ));
            fields.push((
                "losses".to_string(),
                Json::Int(get_i64("losses") + i64::from(!won)),
            ));
            fields.push((
                "games_played".to_string(),
                Json::Int(get_i64("games_played") + 1),
            ));
        } else {
            for field in ["wins", "losses", "games_played"] {
                fields.push((field.to_string(), Json::Int(get_i64(field))));
            }
        }
        self.store.update(|root| {
            if !matches!(root, Json::Obj(_)) {
                *root = Json::Obj(Vec::new());
            }
            let Json::Obj(players) = root else { return };
            let key = user_id.to_string();
            if let Some((_, v)) = players.iter_mut().find(|(k, _)| *k == key) {
                *v = Json::Obj(fields);
            } else {
                players.push((key, Json::Obj(fields)));
            }
        });
    }

    /// レート上位（元: get_top_ratings。同点はユーザー ID 順で安定させる）。
    pub fn top(&self, limit: usize) -> Vec<(u64, f64)> {
        let mut rows: Vec<(u64, f64)> = Vec::new();
        if let Json::Obj(players) = self.store.state() {
            for (key, _) in players {
                if let Ok(user_id) = key.parse::<u64>() {
                    rows.push((user_id, self.rating_of(user_id)));
                }
            }
        }
        rows.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        rows.truncate(limit);
        rows
    }
}

/// レートの表示形式（Python の f"{rating:,.0f}" 相当）。
pub fn format_rating(rating: f64) -> String {
    let text = format!("{rating:.0}");
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.as_str()),
    };
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{sign}{out}")
}

/// ハブの「レート」画面（元: JinrouCog.rating_embed のテキスト版）。
/// 上位者は名前解決ができないためメンションで出す。
pub fn rating_embed(data: &Data, user_id: u64, user_name: &str) -> CreateEmbed {
    let (rating, top) = {
        let store = data.jinrou_ratings.lock().unwrap();
        (store.rating_of(user_id), store.top(10))
    };
    let ranking_text = if top.is_empty() {
        "ランキングデータがまだありません。".to_string()
    } else {
        top.iter()
            .enumerate()
            .map(|(i, (id, r))| format!("{}. **<@{id}>**: {} pts", i + 1, format_rating(*r)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    CreateEmbed::new()
        .title("人狼レーティング")
        .description(format!(
            "**{user_name}** さんのレート: {} pts\n\n**レート上位10人**\n{ranking_text}",
            format_rating(rating)
        ))
        .color(serenity::Colour::new(0xFF_FF_FF))
}

// ---------------------------------------------------------------------------
// 勝敗の記録（元: results.py の _record_team_win と entry.py の
// _process_elo_ratings）
// ---------------------------------------------------------------------------

/// 陣営勝利の記録: party_ranking への勝利記録＋Elo 更新。
pub fn record_team_result(
    deps: &JinrouDeps,
    guild_id: u64,
    game: &JinrouGame,
    winner_is_wolf: bool,
) {
    let winners = team_winners(game, winner_is_wolf);
    party::record_wins_ranking(&deps.party_ranking, guild_id, GAME_ID, &winners);
    process_elo(deps, game, winner_is_wolf);
}

/// AI 補完戦の陣営勝利の記録（元: results.py の _record_wins が AI 席を
/// 除外し、entry.py の _process_elo_ratings が AI 補完戦をレート対象外
/// にする）。勝利記録は人間の勝者だけ、Elo は更新しない。
pub fn record_team_result_ai(
    deps: &JinrouDeps,
    guild_id: u64,
    game: &JinrouGame,
    winner_is_wolf: bool,
    ai: &ai_fill::AiFillState,
) {
    let winners: Vec<u64> = team_winners(game, winner_is_wolf)
        .into_iter()
        .filter(|pid| !ai.is_ai(*pid))
        .collect();
    party::record_wins_ranking(&deps.party_ranking, guild_id, GAME_ID, &winners);
}

/// Elo レーティングの更新（元: _process_elo_ratings）。
/// 全員の現在レートを先に読み、平均との対戦として1回だけ計算する。
pub fn process_elo(deps: &JinrouDeps, game: &JinrouGame, winner_is_wolf: bool) {
    if game.players.is_empty() {
        return;
    }
    let mut store = deps.ratings.lock().unwrap();
    let before: HashMap<u64, f64> = game
        .players
        .iter()
        .map(|&p| (p, store.rating_of(p)))
        .collect();
    let avg = before.values().sum::<f64>() / before.len() as f64;
    for &p in &game.players {
        let rating = before[&p];
        let player_is_wolf_side = game.is_wolf_side(p);
        let won = player_is_wolf_side == winner_is_wolf;
        let change = if won {
            elo_change(rating, avg, player_is_wolf_side).0
        } else {
            elo_change(avg, rating, !player_is_wolf_side).1
        };
        store.set_rating(p, (rating + change).max(0.0), Some(won));
    }
}

// ---------------------------------------------------------------------------
// 強制終了（元: lifecycle.py の force_end の判定部）
// ---------------------------------------------------------------------------

/// force_end の結果。メッセージ文面は呼び出し側（ハブ）が組み立てる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceEnd {
    /// 実行中のゲームが無い。
    NotRunning,
    /// 参加者・ホスト・管理者ではない。
    NotAllowed,
    /// 終了を受け付けた。投了として記録される場合は勝者陣営（人狼側か）。
    Accepted {
        surrender_winner_is_wolf: Option<bool>,
    },
}

/// ハブの「ゲームを終了」から呼ぶ。実際の終了処理は対局ループが
/// end_request を見て行う（投了の記録・最終開示を含む）。
pub fn force_end(data: &Data, channel_id: u64, user_id: u64, has_admin_perms: bool) -> ForceEnd {
    let Some(session) = session_of(data, channel_id) else {
        return ForceEnd::NotRunning;
    };
    let accepted = session.with_game(|game| {
        if !game.is_running {
            return None;
        }
        if !can_end_game(game, user_id, has_admin_perms) {
            return Some(ForceEnd::NotAllowed);
        }
        Some(ForceEnd::Accepted {
            surrender_winner_is_wolf: surrender_winner_is_wolf(game, user_id),
        })
    });
    match accepted {
        None => ForceEnd::NotRunning,
        Some(result @ ForceEnd::Accepted { .. }) => {
            *session.end_request.lock().unwrap() = Some(user_id);
            // Python 版 force_end どおり、その場で終了状態にして各フェーズの
            // 待ちを起こす（投了の記録・最終開示は対局ループ側が行う）。
            session.with_game(|game| {
                game.is_running = false;
                game.in_night_phase = false;
                game.in_discussion = false;
                game.silenced_players.clear();
            });
            session
                .chairman_skip
                .store(true, std::sync::atomic::Ordering::SeqCst);
            // 元: force_end の clear_safely。復旧対象から外す。
            snapshot::clear_snapshot(&data.game_restore, &session);
            result
        }
        Some(result) => result,
    }
}

// ---------------------------------------------------------------------------
// ガイド文（元: jinrou_guide.py）
// ---------------------------------------------------------------------------

/// 勝利条件の個別説明（jinrou_guide.WIN_OVERRIDES）。
fn win_condition(role: &str) -> String {
    match role {
"ハゲ" => return "投票で追放されたら、あなたの勝ち。陣営の勝敗には含まれません。".to_string(),
"コウモリむに" => {
return "最後まで生き残れば、どちらの陣営が勝っても追加で勝ち。追放では勝てません。"
.to_string()
}
"ワンころ" => {
return "飼い主が生きていれば村人陣営と一緒に勝ちます。飼い主が死ぬかいないと人狼側になります。"
.to_string()
}
_ => {}
}
    if is_wolf_side_role(role) {
        return "人狼の数が村人と同じ以上になれば、人狼陣営の勝ちです。".to_string();
    }
    let side = help_role(role).map(|r| r.1).unwrap_or("不明");
    if side == "第三者陣営" {
        "人狼が全滅すれば勝ち（勝敗の判定では村人側として数えられます）。".to_string()
    } else {
        "人狼を全員追放・退治すれば、村人陣営の勝ちです。".to_string()
    }
}

/// 夜にやること（jinrou_guide.NIGHT_TODO / PASSIVE_TODO）。
fn night_todo(role: &str) -> &'static str {
    match role {
"人狼" | "デカ狼" => "「夜のアクション」から、襲う相手を 1 人選びます。仲間と相談しましょう。",
"ヤンデレ" => "「夜のアクション」から対象を 1 人選びます。",
"占い師" => "「夜のアクション」から占う相手を 1 人選びます。白か黒かが分かります。",
"大霊媒師" => {
"「夜のアクション」から死者を 1 人選ぶと、役職まで分かります（死者がいなければ待機）。"
}
"騎士" => "「夜のアクション」から守る相手を 1 人選びます（自分は守れません）。",
"罠師" => "「夜のアクション」から守る相手を 1 人選びます。そこを襲った狼を返り討ちにします。",
"マサイ族" => "「夜のアクション」から観察する相手を 1 人選びます。",
"陽キャ" => "「夜のアクション」から連れ込む相手を 1 人選びます。",
"ミュージシャン" => "「夜のアクション」を押すとパーティを開きます（ゲーム中 1 回だけ）。",
"ワンころ" => "最初の夜に「夜のアクション」から飼い主を 1 人選びます。",
"あごむに破道砲" => {
"第 3 夜から「夜のアクション」で道連れにする相手を選べます。それまでは待機です。"
}
"ネット民" => "夜のあいだも発言できます。昼は発言できないので、夜に情報を出しましょう。",
_ => "夜にやることはありません。「夜のアクション」を押しても何も起きないので、朝まで待ちましょう。",
}
}

/// 役職ガイドページの URL（jinrou_guide.role_url。スラッグ形式）。
fn role_url(role: &str) -> String {
    match help_role(role) {
        Some(row) => format!("https://agobot.app/jinrou/roles/{}", row.4),
        None => "https://agobot.app/jinrou/roles".to_string(),
    }
}

/// 役職ガイド本文（jinrou_guide.guide_text）。
pub fn guide_text(role: &str) -> String {
    let (side, desc) = match help_role(role) {
        Some(row) => (row.1, row.2),
        None => (
            "不明",
            "この役職の説明はまだありません。下のリンクを見てください。",
        ),
    };
    [
        ("陣営", side.to_string()),
        ("能力", desc.to_string()),
        ("勝利条件", win_condition(role)),
        ("今夜やること", night_todo(role).to_string()),
        ("くわしく", role_url(role)),
    ]
    .iter()
    .map(|(name, value)| format!("🔰 {name}: {value}"))
    .collect::<Vec<_>>()
    .join("\n")
}

/// フェーズヘルプの (タイトル, 本文)（jinrou_guide.phase_text）。
pub fn phase_text(phase: &str, role: Option<&str>) -> (String, String) {
    let (title, body) = match phase {
"night" => (
"🌙 夜のフェーズ",
"・時間は 1 分です。ネット民以外は発言できません。\n・能力がある人は「夜のアクション」ボタンから対象を選びます。結果はあなたにだけ届きます。\n・人狼は 1 人を襲います。朝になると、夜に起きたことが発表されます。",
),
"day" => (
"☀️ 昼の議論",
"・全員で話し合って、人狼だと思う人を探します（ネット民は発言できません）。\n・占い師などは、結果を言うかどうか作戦を考えましょう。\n・議長は「スキップ」で議論を終えたり、1 回だけ「強制投票」ができます。\n・時間が来ると投票に移ります。",
),
"vote" => (
"🗳️ 投票フェーズ",
"・生きている人は、追放したい人を 1 人選びます。時間は 40 秒です。\n・いちばん票が多かった人が追放されます。投票がなければ追放はありません。\n・ハゲは追放されると勝ち。よく考えて投票しましょう。",
),
_ => ("❓ このフェーズ", "画面の案内に従ってください。"),
};
    let mut lines = vec![body.to_string()];
    if let Some(role) = role {
        if phase == "night" {
            lines.push(format!("**あなた（{role}）の今夜やること**"));
            lines.push(night_todo(role).to_string());
        } else {
            lines.push(format!("**あなたの役職: {role}**"));
            lines.push(win_condition(role));
        }
    }
    lines.push(format!("役職ガイド: {}", role_url(role.unwrap_or(""))));
    (title.to_string(), lines.join("\n"))
}

// ---------------------------------------------------------------------------
// 役職確認（元: views.py の RoleCheckView._on_check）
// ---------------------------------------------------------------------------

/// 表示用役職 → 役職確認画像のファイル名（元: views.py の role_image_map）。
/// Assets/ 配下の実ファイル名そのまま。
pub fn role_image_file(display_role: &str) -> Option<&'static str> {
    Some(match display_role {
        "一般通過あごむに" => "NOMAL.PNG",
        "人狼" => "JINROU.PNG",
        "マサイ族" => "MASAI.PNG",
        "メンヘラ" => "MENHERA.PNG",
        "入狼" => "NYUROU.PNG",
        "騎士" => "KISHI.PNG",
        "占い師" => "URANAI.PNG",
        "霊媒師" => "REIBAI.PNG",
        "パン屋" => "PANYA.PNG",
        "狂人" => "KYOJIN.PNG",
        "ハゲ" => "HAGE.PNG",
        "デカ狼" => "DEKAROU.PNG",
        "あごむに破道砲" => "AGOMUNIHADOHOU.PNG",
        "ワンころ" => "WANKORO.PNG",
        "タフむに" => "TAHUMUNI.PNG",
        "狂信者" => "KYOUSINSYA.PNG",
        "罠師" => "WANASI.PNG",
        "議長" => "GITYO.PNG",
        "ビー玉ブレイカー" => "BI-BURE.PNG",
        "リア充" => "RIAJUU.PNG",
        "貴族" => "KIZOKU.PNG",
        "奴隷" => "DOREI.PNG",
        "コウモリむに" => "KOUMORI.PNG",
        "大霊媒師" => "DAIREIBAI.PNG",
        "陽キャ" => "765f556c89af682d.png",
        "ミュージシャン" => "246d72bdb68e5372.png",
        "もくもく" => "cd60d2fa8afdb21f.png",
        "ネット民" => "af863387bd48b0f5.png",
        "アホ" => "NOMAL.PNG",
        _ => return None,
    })
}

/// 役職確認パネルの (タイトル, 本文)。参加者でなければ None。
pub fn role_check_panel(session: &JinrouSession, user_id: u64) -> Option<(String, String)> {
    let (display_role, body) = session.with_game(|game| {
        let _real_role = game.role_of(user_id)?;
        let display_role = game.display_role(user_id, false);
        let wolves = game
            .players
            .iter()
            .filter(|&&p| matches!(game.role_of(p), Some("人狼") | Some("デカ狼")))
            .map(|&p| session.name_of(p))
            .collect::<Vec<_>>();
        let wolves = if wolves.is_empty() {
            "なし".to_string()
        } else {
            wolves.join("、")
        };
        let mut partner = "なし".to_string();
        for &(a, b) in &game.riacchu_pairs {
            if a == user_id {
                partner = session.name_of(b);
            } else if b == user_id {
                partner = session.name_of(a);
            }
        }
        let slave = game
            .kizoku_slave
            .get(&user_id)
            .map(|&s| session.name_of(s))
            .unwrap_or_else(|| "なし".to_string());
        let kizoku = game
            .kizoku_slave
            .iter()
            .find(|(_, &s)| s == user_id)
            .map(|(&k, _)| session.name_of(k))
            .unwrap_or_else(|| "なし".to_string());
        let desc = role_description(display_role, &wolves, &partner, &slave, &kizoku);
        Some((
            display_role,
            format!("{desc}\n\n{}", guide_text(display_role)),
        ))
    })?;
    Some((format!("あなたの役職は 【{display_role}】 です"), body))
}

/// 役職ごとの説明文（views.py の descs）。表示用役職で引く。
fn role_description(
    display_role: &str,
    wolves: &str,
    partner: &str,
    slave: &str,
    kizoku: &str,
) -> String {
    match display_role {
"一般通過あごむに" => "一般通過あごむに。空気より存在感が薄い。".to_string(),
"占い師" => "毎晩1人を占える。白か黒か結果が出る。金がないのでビー玉で占っている。".to_string(),
"霊媒師" => "昨日追放された者が白か黒かを昼に通知される仕事。".to_string(),
"大霊媒師" => "霊媒師の上位職。追放者の白黒+役職を通知される。さらに夜に死者ならば誰でも選んで調べることができ役職まで判明する。".to_string(),
"人狼" => format!("村人を食べる。仲間: {wolves}"),
"騎士" => "毎晩一人をつまようじで守る。".to_string(),
"罠師" => "毎晩一人を守る。狼が守った対象を攻撃した場合、その狼を返り討ちにする。騎士の上位職。".to_string(),
"狂人" => "人狼の味方。基本的に無能である。".to_string(),
"ハゲ" => "追放されたら勝てる。髪の毛が観測できないバグが発生している。".to_string(),
"コウモリむに" => "ハゲの上位職。追放されても勝利できない。ただし最後まで生き残れば個人追加勝利できる。".to_string(),
"メンヘラ" => "自分に関与した者を物理的に消す。占うと黒判定が出る。".to_string(),
"あごむに破道砲" => "自らを弾にして1人を狙い撃ちできるが、誤発してもう1人殺す。（※3日目の夜以降に使用可能）".to_string(),
"デカ狼" => format!("占い師に賄賂を払って白判定にする（霊媒師には黒と出る）。仲間: {wolves}"),
"パン屋" => "生きているうちは朝にパンを配る。死んでいてもなぜかパンが届く。".to_string(),
"マサイ族" => "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。".to_string(),
"入狼" => "生まれた名前が悪かった。ビー玉で占ってるやつに黒と誤解される哀れな村陣営。".to_string(),
"ワンころ" => "最初の夜に飼い主を決める。飼い主がいないと野生化して人狼になる。占うと黒判定が出る。".to_string(),
"タフむに" => "殺された時に殺し返す根性のある一般通過あごむに。".to_string(),
"狂信者" => format!("人狼とデカ狼を知っている熱狂的な人狼ファン。 仲間: {wolves}"),
"議長" => "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。".to_string(),
"ビー玉ブレイカー" => "あなたが生きているだけで占い師の判定が30%の確率で逆転する。パッシブ効果のため夜は何もしなくていい。".to_string(),
"リア充" => format!("リア充。パートナー: {partner}。片方が死ぬと両方道連れになる。"),
"貴族" => format!("貴族。奴隷が生きている間は死を自動的に肩代わりさせることができる。奴隷: {slave}"),
"奴隷" => format!("奴隷。貴族が死亡判定を受けると代わりに死ぬ運命。貴族: {kizoku}"),
"陽キャ" => "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら自分が死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は夜のアクションを酔い潰してキャンセルする。".to_string(),
"ミュージシャン" => "陽キャの発展職。ゲーム中1度だけ夜にランダム4人をパーティに招待できる。招待者は狼から守られ夜のアクションもキャンセル。人狼が混じっていたら30%で村人側の1人が死亡。".to_string(),
"もくもく" => "ビー玉ブレイカーの発展職。あなたが生きている間（最大3ターン）は全員の役職構成が非公開になる。死ぬか3ターン経過すると役職構成が公開される。占い師の判定30%逆転効果も継承。".to_string(),
"ネット民" => "ネット弁慶。一般の役職と異なり、発言できるタイミングが昼と夜で完全に逆転する変人。".to_string(),
"ヤンデレ" => format!("メンヘラの発展職。ランダムに選ばれた人狼に夜関わった人間をすべて物理的に消去する。仲間: {wolves}"),
"アホ" => "役職効果なく村人陣営。占うと白判定となる。".to_string(),
_ => "詳細なし".to_string(),
}
}

// ---------------------------------------------------------------------------
// 永続コンポーネントの処理（main の InteractionCreate から振り分け）
// 元: views.py の RoleCheckView / jinrou_guide.PhaseHelpButton
// ---------------------------------------------------------------------------

async fn respond_ephemeral_embed(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    title: &str,
    body: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(CreateEmbed::new().title(title).description(body))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

async fn respond_ephemeral_text(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// 「jinrou:」で始まる custom_id のコンポーネント処理。
/// 対局ループが所有するパネル（募集・夜・投票など）はループ側のコレクタが
/// 受けるため、ここでは永続ボタン（役職確認・フェーズヘルプ）だけを扱う。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) {
    let custom_id = interaction.data.custom_id.as_str();
    let result = match custom_id {
        "jinrou:rolecheck" => handle_role_check(ctx, data, interaction).await,
        id if id.starts_with("jinrou:global:join:") => {
            let origin = id
                .strip_prefix("jinrou:global:join:")
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            handle_global_join(ctx, data, interaction, origin).await
        }
        id if id.starts_with("jinrou:help:") => {
            let phase = id.strip_prefix("jinrou:help:").unwrap_or("");
            handle_phase_help(ctx, data, interaction, phase).await
        }
        _ => Ok(()),
    };
    if let Err(error) = result {
        tracing::error!("人狼のコンポーネント処理に失敗しました ({custom_id}): {error}");
    }
}

async fn handle_role_check(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let user_id = interaction.user.id.get();
    let session = find_session(data, interaction.channel_id.get());
    let panel = session
        .as_ref()
        .and_then(|session| role_check_panel(session, user_id));
    let Some((title, body)) = panel else {
        return respond_ephemeral_text(ctx, interaction, "あなたはゲームに参加していません。")
            .await;
    };
    // 役職画像（元: RoleCheckView._on_check の MediaGallery）。
    // 素材が読めた場合だけ Embed 画像＋添付で付ける。
    let image = session.as_ref().and_then(|session| {
        session.with_game(|game| {
            game.role_of(user_id)?;
            role_image_file(game.display_role(user_id, false))
        })
    });
    let bytes = image.and_then(|file| std::fs::read(format!("Assets/{file}")).ok());
    let mut embed = CreateEmbed::new().title(title).description(body);
    let mut message = CreateInteractionResponseMessage::new().ephemeral(true);
    if let Some(bytes) = bytes {
        embed = embed.image("attachment://role_img.png");
        message = message.add_file(CreateAttachment::bytes(bytes, "role_img.png"));
    }
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Message(message.embed(embed)),
        )
        .await?;
    Ok(())
}

/// グローバル対局への合流ボタン（元: views.py の GlobalJoinView._on_join）。
async fn handle_global_join(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    origin_channel_id: u64,
) -> Result<(), Error> {
    let user_id = interaction.user.id.get();
    let display_name = interaction
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .filter(|nick| !nick.is_empty())
        .or_else(|| interaction.user.global_name.clone())
        .unwrap_or_else(|| interaction.user.name.clone());
    let channel_id = interaction.channel_id.get();
    // 元: cog.games["global"] is not self.game の同一性チェック。
    // パネルを出した対局と現在のグローバル対局が食い違えば終了扱い。
    let Some(session) = data.jinrou_global.lock().unwrap().clone() else {
        return respond_ephemeral_text(ctx, interaction, "この募集は既に終了しています。").await;
    };
    if session.channel_id != origin_channel_id {
        return respond_ephemeral_text(ctx, interaction, "この募集は既に終了しています。").await;
    }
    enum Join {
        Ended,
        Started,
        Already,
        Full,
        Joined,
    }
    let outcome = session.with_game(|game| {
        if !game.is_running {
            return Join::Ended;
        }
        if game.started {
            return Join::Started;
        }
        if game.players.contains(&user_id) {
            return Join::Already;
        }
        if game.players.len() >= crate::logic::game::jinrou::MAX_PLAYERS {
            return Join::Full;
        }
        if !session.channels.lock().unwrap().contains(&channel_id) {
            session.channels.lock().unwrap().push(channel_id);
        }
        game.players.push(user_id);
        Join::Joined
    });
    match outcome {
        Join::Ended => {
            respond_ephemeral_text(ctx, interaction, "この募集は既に終了しています。").await
        }
        Join::Started => {
            respond_ephemeral_text(ctx, interaction, "ゲームは既に開始されています。").await
        }
        Join::Already => respond_ephemeral_text(ctx, interaction, "既に参加しています。").await,
        Join::Full => {
            respond_ephemeral_text(ctx, interaction, "参加人数が上限に達しています。").await
        }
        Join::Joined => {
            session.set_name(user_id, display_name.clone());
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("{display_name} さんが参加しました。")),
                    ),
                )
                .await?;
            // 他の参加チャンネルへ別サーバーからの参加を通知する。
            let notice = format!(
                "{}{display_name} さんが別のサーバーから参加しました。",
                crate::logic::support::emojis::AGOMUNIMUNI
            );
            let channels = session.channels.lock().unwrap().clone();
            for other in channels {
                if other == channel_id {
                    continue;
                }
                let _ = serenity::ChannelId::new(other)
                    .send_message(
                        ctx,
                        CreateMessage::new()
                            .content(&notice)
                            .allowed_mentions(serenity::CreateAllowedMentions::new()),
                    )
                    .await;
            }
            Ok(())
        }
    }
}

async fn handle_phase_help(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    phase: &str,
) -> Result<(), Error> {
    let user_id = interaction.user.id.get();
    let role = find_session(data, interaction.channel_id.get()).and_then(|session| {
        session.with_game(|game| {
            game.role_of(user_id)
                .map(|_| game.display_role(user_id, false))
        })
    });
    let (title, body) = phase_text(phase, role);
    respond_ephemeral_embed(ctx, interaction, &title, &body).await
}

// ---------------------------------------------------------------------------
// 発言制限（元: lifecycle.py の on_message）
// ---------------------------------------------------------------------------

/// メンション無効化（元: discord.utils.escape_mentions）。
pub fn escape_mentions(content: &str) -> String {
    content
        .replace("@everyone", "@\u{200b}everyone")
        .replace("@here", "@\u{200b}here")
        .replace("<@", "<@\u{200b}")
}

/// グローバル対局の発言を他チャンネルへ Webhook 中継する
/// （元: lifecycle.py の on_message のグローバル中継部）。
/// Webhook 名は "Jinrou-Global"、チャンネルごとに取得/作成して
/// セッションにキャッシュする。
async fn relay_global_message(ctx: &serenity::Context, session: &JinrouSession, msg: &Message) {
    let content = escape_mentions(&msg.content);
    if content.is_empty() {
        return;
    }
    let display_name = msg
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .filter(|nick| !nick.is_empty())
        .unwrap_or_else(|| msg.author.name.clone());
    let guild_name = msg
        .guild_id
        .and_then(|guild_id| ctx.cache.guild(guild_id).map(|guild| guild.name.clone()))
        .unwrap_or_default();
    let username = format!("{display_name} ({guild_name})");
    let avatar = msg.author.face();
    let targets: Vec<u64> = session
        .channels
        .lock()
        .unwrap()
        .iter()
        .copied()
        .filter(|channel| *channel != msg.channel_id.get())
        .collect();
    for target in targets {
        let channel = serenity::ChannelId::new(target);
        let webhook = {
            let cache = session.webhooks.lock().unwrap();
            cache.get(&target).cloned()
        };
        let webhook = match webhook {
            Some(webhook) => Some(webhook),
            None => {
                let found = match channel.webhooks(ctx).await {
                    Ok(list) => list
                        .into_iter()
                        .find(|hook| hook.name.as_deref() == Some("Jinrou-Global")),
                    Err(_) => None,
                };
                let hook = match found {
                    Some(hook) => Some(hook),
                    None => channel
                        .create_webhook(ctx, CreateWebhook::new("Jinrou-Global"))
                        .await
                        .ok(),
                };
                if let Some(hook) = &hook {
                    session
                        .webhooks
                        .lock()
                        .unwrap()
                        .insert(target, hook.clone());
                }
                hook
            }
        };
        if let Some(webhook) = webhook {
            let builder = ExecuteWebhook::new()
                .content(&content)
                .username(&username)
                .avatar_url(&avatar)
                .allowed_mentions(serenity::CreateAllowedMentions::new());
            let _ = webhook.execute(ctx, false, builder).await;
        }
    }
}

/// チャンネル内の発言への介入。削除すべき発言は削除し、議長の
/// 「スキップ」「強制投票」は合図として処理する。グローバル対局では
/// 議論中の発言を他チャンネルへ中継する。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) {
    let Some(session) = find_session(data, msg.channel_id.get()) else {
        return;
    };
    let author_id = msg.author.id.get();
    enum Act {
        None,
        Delete,
        ChairmanSkip,
        ChairmanForce,
    }
    let act = session.with_game(|game| {
        if !game.is_running {
            return Act::None;
        }
        // 死亡・追放された参加者は、昼・夜・投票中を問わず発言できない。
        if game.is_dead_player(author_id) {
            return Act::Delete;
        }
        let role = game.role_of(author_id);
        let alive = game.is_alive(author_id);
        if alive && role == Some(crate::logic::game::jinrou::NETIZEN) {
            if game.in_discussion {
                return Act::Delete;
            }
        } else if game.silenced_players.contains(&author_id) {
            return Act::Delete;
        }
        if game.in_discussion && alive && role == Some(crate::logic::game::jinrou::CHAIRMAN) {
            match msg.content.trim() {
                "スキップ" => return Act::ChairmanSkip,
                "強制投票" if !game.chairman_ketsugu_used => return Act::ChairmanForce,
                _ => {}
            }
        }
        Act::None
    });
    match act {
        Act::None => {
            // AI 補完戦では、人間の公開発言を AI の文脈（公開ログ）へ
            // 取り込む（元: lifecycle.py の on_message。削除対象の発言は
            // ここへ来ない）。
            let capture = session.with_game(|game| game.in_discussion && game.is_alive(author_id));
            if capture {
                let mut ai = session.ai.lock().unwrap();
                if ai.has_seats() {
                    let name = msg
                        .member
                        .as_ref()
                        .and_then(|member| member.nick.clone())
                        .filter(|nick| !nick.is_empty())
                        .unwrap_or_else(|| msg.author.name.clone());
                    ai.public_log.push(ai_fill::AiLogEntry {
                        name,
                        text: msg.content.chars().take(200).collect(),
                    });
                    if ai.public_log.len() > 200 {
                        let overflow = ai.public_log.len() - 200;
                        ai.public_log.drain(..overflow);
                    }
                }
            }
            // グローバル対局: 議論中の発言を他チャンネルへ中継する。
            // 1 秒の発言間隔制限に触れたら削除して中継しない
            // （元: lifecycle.py の last_speak_time チェック）。
            let (is_global_talk, too_fast) = session.with_game(|game| {
                if !(game.is_global && game.in_discussion) {
                    return (false, false);
                }
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                let last = game.last_speak_time.get(&author_id).copied().unwrap_or(0.0);
                if now - last < 1.0 {
                    return (true, true);
                }
                game.last_speak_time.insert(author_id, now);
                (true, false)
            });
            if too_fast {
                let _ = msg.delete(ctx).await;
            } else if is_global_talk {
                relay_global_message(ctx, &session, msg).await;
            }
        }
        Act::Delete => {
            let _ = msg.delete(ctx).await;
        }
        Act::ChairmanSkip => {
            // 既に合図済みなら二重に宣言しない（Python 版は Event の is_set で判定）。
            if !session.chairman_skip.swap(true, Ordering::SeqCst) {
                let _ = msg
                    .channel_id
                    .send_message(
                        ctx,
                        CreateMessage::new().content(
                            "議長がスキップを宣言。議論を終了し投票フェーズに移行します。",
                        ),
                    )
                    .await;
            }
        }
        Act::ChairmanForce => {
            let applied = session.with_game(|game| {
                if game.chairman_ketsugu_used {
                    return false;
                }
                game.chairman_ketsugu_used = true;
                game.chairman_forced_vote = true;
                true
            });
            if applied {
                session.chairman_skip.store(true, Ordering::SeqCst);
                let _ = msg
                    .channel_id
                    .send_message(
                        ctx,
                        CreateMessage::new().content(
                            "議長が強制投票を宣言！ 議論を中断し、議長による投票に移行します。",
                        ),
                    )
                    .await;
            }
        }
    }
}

/// DM を送る（失敗は無視。元: 各所の try/except 付き member.send）。
pub async fn send_dm(http: &serenity::Context, user_id: u64, content: &str) {
    if let Ok(dm) = serenity::UserId::new(user_id).create_dm_channel(http).await {
        let _ = dm
            .send_message(http, CreateMessage::new().content(content))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_mentions_neutralizes() {
        assert_eq!(escape_mentions("@everyone やあ"), "@\u{200b}everyone やあ");
        assert_eq!(escape_mentions("@here"), "@\u{200b}here");
        assert_eq!(escape_mentions("<@123>"), "<@\u{200b}123>");
        assert_eq!(escape_mentions("通常の文"), "通常の文");
    }

    #[test]
    fn role_image_file_covers_map() {
        assert_eq!(role_image_file("一般通過あごむに"), Some("NOMAL.PNG"));
        assert_eq!(role_image_file("人狼"), Some("JINROU.PNG"));
        assert_eq!(role_image_file("アホ"), Some("NOMAL.PNG"));
        assert_eq!(role_image_file("陽キャ"), Some("765f556c89af682d.png"));
        assert_eq!(role_image_file("ネット民"), Some("af863387bd48b0f5.png"));
        assert_eq!(role_image_file("存在しない役職"), None);
    }

    #[test]
    fn format_rating_commas() {
        assert_eq!(format_rating(1500.0), "1,500");
        assert_eq!(format_rating(999.4), "999");
        assert_eq!(format_rating(12345.6), "12,346");
        assert_eq!(format_rating(0.0), "0");
    }

    #[test]
    fn guide_text_includes_all_fields() {
        let text = guide_text("占い師");
        assert!(text.contains("🔰 陣営: 村人陣営"));
        assert!(text.contains("🔰 勝利条件: 人狼を全員追放・退治すれば、村人陣営の勝ちです。"));
        assert!(text.contains("🔰 くわしく: https://agobot.app/jinrou/roles/seer"));
        // ハゲは個別の勝利条件、ワンころも個別。
        assert!(guide_text("ハゲ").contains("投票で追放されたら、あなたの勝ち"));
        assert!(guide_text("人狼").contains("人狼の数が村人と同じ以上になれば"));
        // 未知の役職は汎用文。
        let text = guide_text("存在しない役職");
        assert!(text.contains("この役職の説明はまだありません"));
        assert!(text.contains("https://agobot.app/jinrou/roles"));
    }

    #[test]
    fn phase_text_variants() {
        let (title, body) = phase_text("night", Some("占い師"));
        assert_eq!(title, "🌙 夜のフェーズ");
        assert!(body.contains("あなた（占い師）の今夜やること"));
        let (title, body) = phase_text("vote", None);
        assert_eq!(title, "🗳️ 投票フェーズ");
        assert!(!body.contains("あなたの役職"));
        let (title, _) = phase_text("unknown", None);
        assert_eq!(title, "❓ このフェーズ");
    }

    #[test]
    fn ratings_store_roundtrip() {
        let path = std::env::temp_dir().join(format!(
            "agobot-jinrou-ratings-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut store = JinrouRatings {
            store: JsonStore::load_with(path.clone(), DirtyFlush::new(1, Duration::from_secs(0))),
        };
        assert_eq!(store.rating_of(42), 1500.0);
        store.set_rating(42, 1516.0, Some(true));
        store.set_rating(7, 1400.0, Some(false));
        assert_eq!(store.rating_of(42), 1516.0);
        let top = store.top(10);
        assert_eq!(top, vec![(42, 1516.0), (7, 1400.0)]);
        // 再読み込みしても残る（即時フラッシュ設定）。
        let store2 = JinrouRatings {
            store: JsonStore::load_with(path.clone(), DirtyFlush::new(1, Duration::from_secs(0))),
        };
        assert_eq!(store2.rating_of(42), 1516.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn role_check_panel_uses_display_role() {
        use crate::logic::game::jinrou::{AHO, SEER, WEREWOLF};
        let session = JinrouSession::new(1, 2, 99);
        session.set_name(1, "太郎".to_string());
        session.set_name(2, "花子".to_string());
        session.set_name(3, "次郎".to_string());
        session.with_game(|game| {
            game.players = vec![1, 2, 3];
            game.roles.insert(1, WEREWOLF);
            game.roles.insert(2, AHO);
            game.roles.insert(3, SEER);
            game.aho_fake_role
                .insert(2, crate::logic::game::jinrou::MADMAN);
            game.alive_players = vec![1, 2, 3];
            game.started = true;
        });
        // アホは偽装役職（狂人）で案内される。
        let (title, body) = role_check_panel(&session, 2).unwrap();
        assert_eq!(title, "あなたの役職は 【狂人】 です");
        assert!(body.contains("人狼の味方"));
        // 人狼には仲間の名前が出る。
        let (_, body) = role_check_panel(&session, 1).unwrap();
        assert!(body.contains("仲間: 太郎"));
        // 参加者でなければ None。
        assert!(role_check_panel(&session, 42).is_none());
    }
}
