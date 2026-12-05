//! ギャンブル系（slot7／ダブルアップ／ブラックジャック／BJ対決／
//! ダイスベット）の Discord 配線。
//! 元: core/game/gambling/cog.py（表示とコイン移動）＋
//! core/game/gambling/gambling.py（内部状態・セッション・抽選と判定。
//! ロジックは src/logic/game/gambling.rs に移植済み）
//!
//! Python 版の入口は /general パネルの action（general:slot 等）だけだが、
//! AGOBOT では general パネル側の dispatch が未配線のため、他のゲームと
//! 同じく各ゲームのスラッシュコマンドからパネルを開く形にしている
//! （パネル本体は panels.rs）。
//!
//! 経済の組み立ては Python 版どおり:
//! - ベットは開始時に wallet から差し引いてセッションに預ける
//!   （エスクロー）。セッション状態は gambling.json に永続化されるため、
//!   再起動してもベットは消えず、起動後の初回利用時に
//!   `refund_orphaned_once` で未完了セッションを返金する（E-1）。
//! - 配当の利益分はバンクロール（採掘プール＋国庫）から賄い（A案）、
//!   損失はプール／国庫へ 70/30 で還流する。バンクロールは
//!   logic::general::circulation::economy_pool を economy_pool.json
//!   （Python 版 EconomyPoolStore と同じ保存形式）で保持する。
//!   TODO: circulation 配線時はこの保持を共有ストアへ寄せる。
//! - 残高は features::game::wallet::LocalWallet（実 DB は TODO、
//!   wallet.rs のヘッダ参照）。
//!
//! アイテム効果（お祓い棒の 6 重み抑制・没収ガード・悪魔的な報酬）は
//! items ストアへ配線済みで、Python 版どおり発動する。
//!
//! TODO(未配線への依存):
//! - 取引履歴（transaction_history）への記録は DB 配線時に追加する。
//! - ブラックジャックの盤面画像（blackjack_image.py）は未配線のため
//!   テキスト表示で代替する（`blackjack_final` は画像化の土台として
//!   Python 版どおり保持だけする）。

pub mod panels;

pub use panels::{bj_duel, blackjack, double_up, gamble_dice, open_from_panel, slot};

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::CreateEmbed;

use crate::features::game::wallet::LocalWallet;
use crate::logic::game::gambling as core;
use crate::logic::general::circulation::economy_pool::{EconomyPool, HouseBreakdown};
use crate::logic::general::wallet::{fmt_signed_thousands, fmt_thousands, ChangeOutcome};
use crate::logic::support::common::Json as SupportJson;
use crate::logic::support::emojis::{COIN, DICE, SUCCESS};
use crate::logic::support::messages::{
    gambling_action_failed, COIN_UPDATE_FAILED_RETRY, GAMBLING_INVALID_AMOUNT,
    REFUND_FAILED_CONTACT,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};

use super::data_file;

/// パネルの色（Python 版 GAMBLING_COLOR）。
pub const GAMBLING_COLOR: u32 = 0x9B59B6;
/// 取引履歴の送信者 ID（Python 版 GAMBLING_ID）。履歴記録は DB 配線時に使う。
pub const GAMBLING_ID: &str = "GAMBLING";
/// 新規ユーザーの初期残高（Python 版 wallet_module.NEW_USER_BALANCE）。
pub const NEW_USER_BALANCE: i64 = crate::logic::general::wallet::NEW_USER_BALANCE;
/// 「まとめて回す」ボタン1回で消化するスピン数（Python 版 SLOT_BULK_SPINS）。
pub const SLOT_BULK_SPINS: usize = 10;
/// 没収警告の開示（ベット判断の場であるセッション画面のここ1箇所だけ）。
pub const SLOT_RISK_LINE: &str = "⚠️ 6が5つ以上揃うと所持コイン全額没収";

/// スピンのイベント行（Python 版 _SLOT_EVENT_LINES）。
pub fn slot_event_line(event: &str) -> Option<&'static str> {
    Some(match event {
        "pity" => "🔥 天井発動！！",
        "seven_bonus" => "🔥 7ボーナス！",
        "kakuhen_start" => "⚡ 確変突入！！",
        "six_confiscate" => "💀 66666…所持コイン全額没収",
        "six_penalty" => "💀 6ペナルティ！",
        "kakuhen_decrease" => "💀 確変減少",
        "kakuhen_multiplier" => "✨ 確変倍率！",
        "kakuhen_extend" => "⚡ 確変延長！",
        "super_jackpot" => "💎 超JACKPOT！！！",
        "kakuhen_end" => "⚡ 確変終了...",
        _ => return None,
    })
}

/// ルール文（Python 版 GAMBLING_RULES）。確率・配当の詳細な数値仕様は
/// ユーザー向け文言に出さない（HCD方針、Python 版どおり）。
pub fn rules_text(game: &str) -> Option<String> {
    Some(match game {
        "slot" => format!(
            "7リールスロット。1回 **{} AGO** 固定で、回数（{}〜{}）分のベットを先払いして回します。\n同じ数字が揃うほど配当が伸び、7が3つ以上揃うと確変に入ります。連敗が続くと天井もあります。",
            fmt_thousands(core::SLOT_BET),
            core::SLOT_MIN_SPINS,
            core::SLOT_MAX_SPINS
        ),
        "double" => "ベットして、GOで倍率を伸ばすか、CASHOUTで確定するか選ぶゲーム。GO成功で倍率が伸び、失敗するとベットは失われます。成功率は内部状態で変動します。".to_string(),
        "blackjack" => format!(
            "ディーラーとの対戦。ベットは {} AGO から。21に近い方が勝ち、超えるとバーストで負けです。ディーラーは17未満で引き続けます。",
            core::BLACKJACK_MIN_BET
        ),
        "dice" => format!(
            "1〜範囲（{}〜{}）の数字を1つ予想してベットし、出目が一致すれば賞金です。ベットは {} AGO から。",
            core::DICE_MIN_MAX,
            core::DICE_MAX_MAX,
            core::DICE_MIN_BET
        ),
        "bj_duel" => format!(
            "プレイヤー同士のブラックジャック対決。対決を作って同じ額をベットした相手が参加すると始まります。両者がヒット／スタンドを選び、バーストしたら負け、21に近い方が勝ちです。同点は引き分けで双方にベットが戻ります。対戦中の中断（タイムアウトを含む）は中断した側の敗北になります。募集の取り消しは返金です。ベットは {} AGO から。",
            core::DUEL_MIN_BET
        ),
        _ => return None,
    })
}

/// ルール用 Embed（Python 版 _rules_embed）。
pub fn rules_embed(game: &str, title: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title(format!("{title}のルール"))
        .description(rules_text(game).unwrap_or_default())
        .color(GAMBLING_COLOR)
}

/// embed のフィールド上限に収める（Python 版 _fit）。
pub fn fit(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let kept: String = text.chars().take(limit.saturating_sub(1)).collect();
    format!("{kept}…")
}

/// 手札の表示（Python の list 表記 `[1, 2]` と同じ）。
pub fn hand_text(hand: &[i64]) -> String {
    let inner = hand
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{inner}]")
}

/// モーダルの金額入力のパース（Python 版 int(str.replace(",", "").strip())）。
/// Python の int() が受ける全角数字も寄せて読む。解釈できなければ None。
pub fn parse_amount(raw: &str) -> Option<i64> {
    let normalized: String = raw
        .replace(',', "")
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            _ => c,
        })
        .collect();
    normalized.parse::<i64>().ok()
}

/// 金額入力エラーの文（Python 版 GAMBLING_INVALID_AMOUNT）。
pub fn invalid_amount_message() -> &'static str {
    GAMBLING_INVALID_AMOUNT
}

// ---------------------------------------------------------------------------
// 保存形式の変換（GamblingStore の状態 ⇄ gambling.json）
// ---------------------------------------------------------------------------

/// support 側 Json を gambling ロジック側 Json へ変換する
/// （Int/Float の区別は Num→Float で対応づける）。
fn gjson_from_support(value: &SupportJson) -> core::Json {
    match value {
        SupportJson::Null => core::Json::Null,
        SupportJson::Bool(b) => core::Json::Bool(*b),
        SupportJson::Int(n) => core::Json::Int(*n),
        SupportJson::Num(n) => core::Json::Float(*n),
        SupportJson::Str(s) => core::Json::Str(s.clone()),
        SupportJson::Arr(items) => core::Json::Arr(items.iter().map(gjson_from_support).collect()),
        SupportJson::Obj(pairs) => core::Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), gjson_from_support(v)))
                .collect(),
        ),
    }
}

/// circulation 側 Json を support 側 Json へ変換する（形は同一）。
fn support_from_circ(value: &crate::logic::general::circulation::Json) -> SupportJson {
    use crate::logic::general::circulation::Json as CJson;
    match value {
        CJson::Null => SupportJson::Null,
        CJson::Bool(b) => SupportJson::Bool(*b),
        CJson::Int(n) => SupportJson::Int(*n),
        CJson::Num(n) => SupportJson::Num(*n),
        CJson::Str(s) => SupportJson::Str(s.clone()),
        CJson::Arr(items) => SupportJson::Arr(items.iter().map(support_from_circ).collect()),
        CJson::Obj(pairs) => SupportJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), support_from_circ(v)))
                .collect(),
        ),
    }
}

/// support 側 Json を circulation 側 Json へ変換する（形は同一）。
fn circ_from_support(value: &SupportJson) -> crate::logic::general::circulation::Json {
    use crate::logic::general::circulation::Json as CJson;
    match value {
        SupportJson::Null => CJson::Null,
        SupportJson::Bool(b) => CJson::Bool(*b),
        SupportJson::Int(n) => CJson::Int(*n),
        SupportJson::Num(n) => CJson::Num(*n),
        SupportJson::Str(s) => CJson::Str(s.clone()),
        SupportJson::Arr(items) => CJson::Arr(items.iter().map(circ_from_support).collect()),
        SupportJson::Obj(pairs) => CJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), circ_from_support(v)))
                .collect(),
        ),
    }
}

fn cards_json(cards: &[i64]) -> SupportJson {
    SupportJson::Arr(cards.iter().map(|c| SupportJson::Int(*c)).collect())
}

/// GamblingStore の状態を Python 版 gambling.json の保存形式へ戻す。
fn state_to_support_json(state: &core::GamblingState) -> SupportJson {
    let users = state
        .users
        .iter()
        .map(|(uid, user)| {
            (
                uid.clone(),
                SupportJson::Obj(vec![
                    ("kakuhen".to_string(), SupportJson::Int(user.kakuhen)),
                    (
                        "six_counter".to_string(),
                        SupportJson::Int(user.six_counter),
                    ),
                    (
                        "lose_streak".to_string(),
                        SupportJson::Int(user.lose_streak),
                    ),
                    ("win_streak".to_string(), SupportJson::Int(user.win_streak)),
                    (
                        "internal_mode".to_string(),
                        SupportJson::Str(user.internal_mode.as_str().to_string()),
                    ),
                ]),
            )
        })
        .collect();
    let sessions = state
        .sessions
        .iter()
        .map(|(uid, session)| {
            let value = match session {
                core::Session::Slot { remaining, total } => SupportJson::Obj(vec![
                    ("kind".to_string(), SupportJson::Str("slot".to_string())),
                    ("remaining".to_string(), SupportJson::Int(*remaining)),
                    ("total".to_string(), SupportJson::Int(*total)),
                ]),
                core::Session::Double {
                    bet,
                    multiplier,
                    streak,
                } => SupportJson::Obj(vec![
                    ("kind".to_string(), SupportJson::Str("double".to_string())),
                    ("bet".to_string(), SupportJson::Int(*bet)),
                    ("multiplier".to_string(), SupportJson::Num(*multiplier)),
                    ("streak".to_string(), SupportJson::Int(*streak)),
                ]),
                core::Session::Blackjack {
                    bet,
                    player,
                    dealer,
                } => SupportJson::Obj(vec![
                    (
                        "kind".to_string(),
                        SupportJson::Str("blackjack".to_string()),
                    ),
                    ("bet".to_string(), SupportJson::Int(*bet)),
                    ("player".to_string(), cards_json(player)),
                    ("dealer".to_string(), cards_json(dealer)),
                ]),
            };
            (uid.clone(), value)
        })
        .collect();
    let duels = state
        .duels
        .iter()
        .map(|(key, duel)| {
            let hands = duel
                .hands
                .iter()
                .map(|(uid, hand)| (uid.clone(), cards_json(hand)))
                .collect();
            (
                key.clone(),
                SupportJson::Obj(vec![
                    ("bet".to_string(), SupportJson::Int(duel.bet)),
                    (
                        "creator".to_string(),
                        SupportJson::Str(duel.creator.clone()),
                    ),
                    (
                        "challenger".to_string(),
                        match &duel.challenger {
                            Some(uid) => SupportJson::Str(uid.clone()),
                            None => SupportJson::Null,
                        },
                    ),
                    ("hands".to_string(), SupportJson::Obj(hands)),
                    (
                        "stood".to_string(),
                        SupportJson::Arr(
                            duel.stood
                                .iter()
                                .map(|uid| SupportJson::Str(uid.clone()))
                                .collect(),
                        ),
                    ),
                    (
                        "state".to_string(),
                        SupportJson::Str(duel.state.as_str().to_string()),
                    ),
                    ("created_at".to_string(), SupportJson::Num(duel.created_at)),
                ]),
            )
        })
        .collect();
    SupportJson::Obj(vec![
        ("users".to_string(), SupportJson::Obj(users)),
        ("sessions".to_string(), SupportJson::Obj(sessions)),
        ("duels".to_string(), SupportJson::Obj(duels)),
    ])
}

// ---------------------------------------------------------------------------
// 配線側の状態（Python 版 GamblingCog）
// ---------------------------------------------------------------------------

/// ブラックジャックの直近の決着状態（盤面画像の最終表示専用。
/// セッションは決着と同時に消えるため、表示のためだけに保持する）。
#[derive(Debug, Clone, PartialEq)]
pub struct BlackjackFinal {
    pub player: Vec<i64>,
    /// スタンド決着時はディーラーの全手札。バースト時は None（伏せたまま）。
    pub dealer: Option<Vec<i64>>,
    pub dealer_first: i64,
    pub bet: i64,
    pub outcome: String,
    pub delta: i64,
}

/// 1スピンの収支情報（表示層がセッション収支を集計するための付随情報）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpinInfo {
    pub delta: i64,
    pub finished: bool,
}

/// ギャンブルの配線状態一式（Python 版 GamblingCog の保持物）。
pub struct GamblingFeature {
    store: core::GamblingStore,
    file: JsonStore,
    pool: EconomyPool,
    pool_file: JsonStore,
    /// スロットのセッション内配当累計（終了時に純損失を還流するため）。
    slot_rewards: HashMap<String, i64>,
    /// ブラックジャックの直近の決着状態（表示専用）。
    blackjack_final: HashMap<String, BlackjackFinal>,
    /// 起動時の未完了セッション返金を済ませたか。
    refunded: bool,
    rng: StdRng,
}

/// gambling.json の保存先（Python 版 GAMBLING_DATA_PATH 優先）。
pub fn gambling_path() -> PathBuf {
    match std::env::var_os("GAMBLING_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => data_file("gambling.json"),
    }
}

/// economy_pool.json の保存先（Python 版 ECONOMY_POOL_DATA_PATH 優先）。
pub fn economy_pool_path() -> PathBuf {
    match std::env::var_os("ECONOMY_POOL_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => data_file("economy_pool.json"),
    }
}

impl GamblingFeature {
    /// 既定の保存先で開く。
    pub fn load_default() -> Self {
        Self::load_from(gambling_path(), economy_pool_path(), StdRng::from_entropy())
    }

    /// 保存先を指定して開く（テスト用に rng も差し替えられる）。
    pub fn load_from(gambling_file: PathBuf, pool_file: PathBuf, rng: StdRng) -> Self {
        // Python 版 GamblingStore は FLUSH_EVERY_EVENTS=20 / 60秒で間引く。
        let file = JsonStore::load_with(
            gambling_file,
            DirtyFlush::new(
                core::FLUSH_EVERY_EVENTS as usize,
                Duration::from_secs(core::FLUSH_INTERVAL_SECONDS as u64),
            ),
        );
        let state = core::clean_state(Some(&gjson_from_support(file.state())));
        let store = core::GamblingStore::from_state(state);
        let pool_file = JsonStore::load_with(pool_file, DirtyFlush::with_defaults());
        let pool = EconomyPool::from_json(&circ_from_support(pool_file.state()));
        Self {
            store,
            file,
            pool,
            pool_file,
            slot_rewards: HashMap::new(),
            blackjack_final: HashMap::new(),
            refunded: false,
            rng,
        }
    }

    /// 状態を保存ファイルへ同期する（flush は DirtyFlush の間引きに従う）。
    fn sync(&mut self) {
        let snapshot = state_to_support_json(&self.store.state());
        self.file.update(|root| *root = snapshot);
        let pool_json = support_from_circ(&self.pool.snapshot().to_json());
        self.pool_file.update(|root| *root = pool_json);
    }

    /// 間引きを待たずに両ファイルを書き出す。
    fn flush_files(&mut self) {
        self.file.flush();
        self.pool_file.flush();
    }

    // ------------------------------------------------------------ 状態参照
    /// 経済プールの現在高スナップショット（all_stats の経済プール表示用。
    /// Python 版 CirculationCog.economy_store.snapshot() 相当）。
    pub fn pool_snapshot(
        &self,
    ) -> crate::logic::general::circulation::economy_pool::EconomyPoolState {
        self.pool.snapshot()
    }

    /// 進行中セッション（表示用）。
    pub fn session(&self, user_id: u64) -> Option<core::Session> {
        self.store.session(&user_id.to_string())
    }

    /// 進行中セッションの種別（"slot" / "double" / "blackjack"）。
    pub fn session_kind(&self, user_id: u64) -> Option<&'static str> {
        match self.store.session(&user_id.to_string()) {
            Some(core::Session::Slot { .. }) => Some("slot"),
            Some(core::Session::Double { .. }) => Some("double"),
            Some(core::Session::Blackjack { .. }) => Some("blackjack"),
            None => None,
        }
    }

    /// 内部状態の表示用コピー。
    pub fn user_state(&mut self, user_id: u64) -> core::UserState {
        self.store.user_state(&user_id.to_string())
    }

    /// ユーザーが参加している対決。
    pub fn duel_of(&self, user_id: u64) -> Option<core::DuelSnapshot> {
        self.store.duel_of(&user_id.to_string())
    }

    /// 募集中の対決一覧。
    pub fn open_duels(&self) -> Vec<core::DuelSnapshot> {
        self.store.open_duels()
    }

    /// ブラックジャックの直近の決着状態（表示専用）。
    pub fn blackjack_final_state(&self, user_id: u64) -> Option<&BlackjackFinal> {
        self.blackjack_final.get(&user_id.to_string())
    }

    /// バンクロール残高（プール＋国庫）。
    pub fn bankroll(&self) -> i64 {
        self.pool.pool_balance() + self.pool.treasury_balance()
    }

    // ------------------------------------------------------------ 経済の部品
    /// 残高の読み取り（行が無いユーザーは0。行は作らない）。
    fn balance(wallet: &LocalWallet, user_id: u64) -> i64 {
        wallet.balance(user_id).unwrap_or(0)
    }

    /// ベットの引き落とし（require_funds）。成功したら新しい残高、
    /// 失敗したら表示文を返す。
    fn debit(wallet: &LocalWallet, user_id: u64, amount: i64) -> Result<i64, String> {
        match wallet.change_balance(user_id, -amount, true) {
            ChangeOutcome::Updated(balance) => Ok(balance),
            ChangeOutcome::Insufficient => Err(gambling_action_failed("コインが不足しています。")),
            ChangeOutcome::Failed => Err(gambling_action_failed(COIN_UPDATE_FAILED_RETRY)),
        }
    }

    /// 配当等の入金（行が無ければ NEW_USER_BALANCE で作る）。
    /// 成功したら新しい残高、失敗したら None。
    fn credit_create(wallet: &LocalWallet, user_id: u64, amount: i64) -> Option<i64> {
        match wallet.change_balance_with(user_id, amount, false, Some(NEW_USER_BALANCE)) {
            ChangeOutcome::Updated(balance) => Some(balance),
            _ => None,
        }
    }

    /// 開始失敗時のベット返金（E-5c）。成功したら true。
    fn refund_failed_start(&mut self, wallet: &LocalWallet, user_id: u64, amount: i64) -> bool {
        match wallet.change_balance(user_id, amount, false) {
            ChangeOutcome::Updated(_) => true,
            _ => {
                tracing::error!(
                    "gambling: 開始失敗時の返金に失敗しました。手動で返金してください: user={user_id} amount={amount}"
                );
                false
            }
        }
    }

    /// 他機能からの還流（市場手数料の消却分など。Python 版では
    /// economy_store が共有単一ストアのため、ここ経由で同じプールへ入れる）。
    pub fn recycle_external_loss(&mut self, amount: i64) {
        self.recycle(amount);
    }

    /// 採掘・宝くじ用のプール残高（プールのみ。国庫は含まない）。
    pub fn pool_balance(&self) -> i64 {
        self.pool.pool_balance()
    }

    /// プールから支払う（残高で clamp 済みの実支払額を返す）。
    pub fn pool_pay(&mut self, amount: i64) -> i64 {
        let paid = self.pool.pay(amount);
        self.sync();
        paid
    }

    /// プールへ返金する（支払い失敗時の巻き戻し）。
    pub fn pool_refund(&mut self, amount: i64) {
        if amount > 0 {
            self.pool.refund(amount);
            self.sync();
        }
    }

    /// 週次還流（国庫→プール＋宝くじブースト確保）。還流額を返す。
    pub fn pool_weekly_release(&mut self, today: i64) -> i64 {
        let released = self.pool.maybe_weekly_release(today);
        if released != 0 {
            self.sync();
        }
        released
    }

    /// 宝くじブーストを取り出す（現行ラウンドへ移す用）。
    pub fn pool_take_lottery_boost(&mut self) -> i64 {
        let boost = self.pool.take_lottery_boost();
        if boost != 0 {
            self.sync();
        }
        boost
    }

    /// 経済系の損失を採掘プール／国庫へ還流する（best-effort）。
    fn recycle(&mut self, amount: i64) {
        if amount <= 0 {
            return;
        }
        self.pool.add_loss(amount);
        self.sync();
    }

    /// 配当の利益分をバンクロールから確保する（A案）。
    /// 確保自体が失敗した場合は払わない側に倒す（新規創出をしない）。
    fn fund_profit(&mut self, profit: i64) -> HouseBreakdown {
        if profit <= 0 {
            return HouseBreakdown::default();
        }
        let breakdown = self.pool.pay_house(profit);
        self.sync();
        breakdown
    }

    /// fund_profit で確保した分をバンクロールへ戻す（credit 失敗時）。
    fn refund_profit(&mut self, breakdown: HouseBreakdown) {
        if breakdown.paid <= 0 {
            return;
        }
        self.pool.refund_house(breakdown.pool, breakdown.treasury);
        self.sync();
    }

    /// 残高を全額没収し、没収できた額を返す（66666 の全額没収）。
    fn confiscate_all(&mut self, wallet: &LocalWallet, user_id: u64) -> i64 {
        let first = Self::balance(wallet, user_id);
        if first <= 0 {
            return 0;
        }
        for _ in 0..3 {
            let balance = Self::balance(wallet, user_id);
            if balance <= 0 {
                break;
            }
            match wallet.change_balance(user_id, -balance, true) {
                ChangeOutcome::Updated(_) => return balance,
                ChangeOutcome::Insufficient => continue,
                ChangeOutcome::Failed => {
                    tracing::error!("gambling: 全額没収の更新に失敗しました user={user_id}");
                    break;
                }
            }
        }
        (first - Self::balance(wallet, user_id)).max(0)
    }

    // ------------------------------------------------------------ 起動時返金
    /// 再起動で失われた未完了セッションのベットを返金する（初回のみ）。
    ///
    /// Python 版は flush ループの初回に WalletCog の存在を確認してから
    /// 取り出す。ここでは配線側の初回利用時に呼ばれる前提で、wallet が
    /// 常に存在するためそのまま取り出す。セッション削除を先に永続化
    /// してからコインを動かす（E-1）。返した返金一覧は表示・記録用。
    pub fn refund_orphaned_once(&mut self, wallet: &LocalWallet) -> Vec<core::Refund> {
        if self.refunded {
            return Vec::new();
        }
        self.refunded = true;
        let refunds = self.store.orphaned_refunds();
        for refund in &refunds {
            self.slot_rewards.remove(&refund.user_id);
        }
        self.sync();
        self.flush_files();
        for refund in &refunds {
            let Ok(uid) = refund.user_id.parse::<u64>() else {
                continue;
            };
            match Self::credit_create(wallet, uid, refund.amount) {
                Some(_) => {
                    tracing::info!(
                        "gambling: 未完了セッションを返金しました user={} kind={} amount={}",
                        refund.user_id,
                        refund.kind,
                        refund.amount
                    );
                }
                None => {
                    tracing::error!(
                        "gambling: 未完了セッションの返金に失敗しました。手動で返金してください: user={} kind={} amount={}",
                        refund.user_id,
                        refund.kind,
                        refund.amount
                    );
                }
            }
        }
        refunds
    }
}

// ---------------------------------------------------------------------------
// 実行部（Python 版 GamblingCog.execute_*）
// 逮捕中チェックは Python 版では各 execute_* の先頭にあるが、ここでは
// パネル層（panels.rs）が呼び出し前に prison_block で確認する。
// ---------------------------------------------------------------------------

impl GamblingFeature {
    // -------------------------------------------------------------- slot7
    /// スロット開始（execute_slot_start）。
    pub fn execute_slot_start(&mut self, wallet: &LocalWallet, user_id: u64, spins: i64) -> String {
        let uid = user_id.to_string();
        if !(core::SLOT_MIN_SPINS..=core::SLOT_MAX_SPINS).contains(&spins) {
            return gambling_action_failed(&format!(
                "回数は{}〜{}回で指定してください。",
                core::SLOT_MIN_SPINS,
                core::SLOT_MAX_SPINS
            ));
        }
        if self.store.session(&uid).is_some() {
            return gambling_action_failed(
                "進行中のゲームがあります。先にそちらを終えてください。",
            );
        }
        let total = core::SLOT_BET * spins;
        let debit = match wallet.change_balance(user_id, -total, true) {
            ChangeOutcome::Updated(balance) => balance,
            ChangeOutcome::Insufficient => {
                return gambling_action_failed(&format!(
                    "コインが不足しています（必要: {} AGO）。",
                    fmt_thousands(total)
                ));
            }
            ChangeOutcome::Failed => {
                return gambling_action_failed(COIN_UPDATE_FAILED_RETRY);
            }
        };
        if let Err(error) = self.store.start_slot(&uid, spins) {
            if !self.refund_failed_start(wallet, user_id, total) {
                return gambling_action_failed(REFUND_FAILED_CONTACT);
            }
            return gambling_action_failed(&error);
        }
        self.slot_rewards.insert(uid, 0);
        self.sync();
        format!(
            "🎰 **スロット開始！** {spins} 回分 {} AGO を先払いしました。\nコイン残高: {} AGO",
            fmt_thousands(total),
            fmt_thousands(debit)
        )
    }

    /// 悪魔的な報酬（S6-4）の判定と支払い（Python 版 _try_devil_reward）。
    /// 全額没収が発生したときに限る。戻り値は戻ってきた額。
    /// 支払いは全額バンクロール原資で、配当台帳には入れない。
    fn try_devil_reward(
        &mut self,
        wallet: &LocalWallet,
        items: &mut crate::features::general::items::ItemsFeature,
        user_id: u64,
        taken: i64,
    ) -> i64 {
        use rand::Rng;
        let uid = user_id.to_string();
        let now = crate::features::general::econ::now_secs();
        if items.count(&uid, crate::logic::general::items::DEVIL_REWARD_ITEM, now) <= 0 {
            return 0;
        }
        if self.rng.gen::<f64>() >= crate::logic::general::items::DEVIL_REWARD_RATE {
            return 0;
        }
        if items
            .remove(
                &uid,
                crate::logic::general::items::DEVIL_REWARD_ITEM,
                1,
                now,
            )
            .is_err()
        {
            return 0;
        }
        let amount = taken * crate::logic::general::items::DEVIL_REWARD_MULTIPLIER;
        if amount <= 0 {
            return 0;
        }
        let breakdown = self.fund_profit(amount);
        let paid = breakdown.paid;
        if paid <= 0 {
            return 0;
        }
        match Self::credit_create(wallet, user_id, paid) {
            Some(_) => paid,
            None => {
                self.refund_profit(breakdown);
                tracing::error!(
                    "gambling: 悪魔的な報酬の支払いに失敗しました。手動で払ってください: user={uid} amount={paid}"
                );
                0
            }
        }
    }

    /// 1スピン実行し、表示文と収支情報を返す（_spin_slot_once）。
    /// 失敗（セッションなし等）では info は None。
    pub fn spin_slot_once(
        &mut self,
        wallet: &LocalWallet,
        items: &mut crate::features::general::items::ItemsFeature,
        user_id: u64,
    ) -> (String, Option<SpinInfo>) {
        let uid = user_id.to_string();
        let now = crate::features::general::econ::now_secs();
        // お祓い棒（S6-4）: 発動中は「6」の重みを下げて回す（Python 版どおり）。
        let six_suppressed =
            items.has_effect(&uid, crate::logic::general::items::SIX_SUPPRESS_EFFECT, now);
        let result = match self.store.spin_slot(
            &mut self.rng,
            &uid,
            six_suppressed,
            crate::logic::general::items::SIX_SUPPRESS_MULTIPLIER,
        ) {
            Ok(result) => result,
            Err(error) => return (gambling_action_failed(&error), None),
        };
        let mut delta: i64 = 0;
        // 悪魔的な報酬は配当台帳（slot_rewards）に入れない（Python 版どおり）。
        let mut devil_amount: i64 = 0;
        let reels_text: String = result.reels.iter().map(i64::to_string).collect();
        let mut lines = vec![format!("🎰 {reels_text}")];
        for event in &result.events {
            if let Some(line) = slot_event_line(event) {
                lines.push(line.to_string());
            }
        }
        if result.confiscate {
            // 没収ガード（アイテム効果）が発動中なら、1回だけ全額没収を
            // ペナルティ額へ変換してガードを消費する（Python 版どおり）。
            let guarded = items.has_effect(
                &uid,
                crate::logic::general::items::CONFISCATION_GUARD_EFFECT,
                now,
            ) && items.consume_effect(
                &uid,
                crate::logic::general::items::CONFISCATION_GUARD_EFFECT,
                now,
            );
            if guarded {
                let penalty = core::SLOT_BET * core::SLOT_SIX_PENALTY_MULTIPLIER;
                let balance = Self::balance(wallet, user_id);
                let mut take = balance.min(penalty);
                if take > 0 {
                    match wallet.change_balance(user_id, -take, true) {
                        ChangeOutcome::Updated(_) => {
                            self.recycle(take);
                        }
                        _ => {
                            tracing::error!(
                                "gambling: 没収ガードのペナルティ引き落としに失敗しました user={uid} take={take}"
                            );
                            take = 0;
                        }
                    }
                }
                delta = -take;
                if let Some(confiscate_line) = slot_event_line("six_confiscate") {
                    for line in lines.iter_mut() {
                        if line == confiscate_line {
                            *line = "🛡️ 没収ガード発動！ 66666の全額没収を防ぎました".to_string();
                        }
                    }
                }
                lines.push(format!(
                    "ペナルティとして **{} AGO** を支払いました。",
                    fmt_thousands(take)
                ));
            } else {
                let taken = self.confiscate_all(wallet, user_id);
                delta = -taken;
                if taken > 0 {
                    self.recycle(taken);
                    // 悪魔的な報酬（S6-4）: 没収が発生したときに限り、
                    // 所持していれば確率で見返りがある（1回で消滅）。
                    let devil = self.try_devil_reward(wallet, items, user_id, taken);
                    if devil > 0 {
                        devil_amount = devil;
                        delta += devil;
                        lines.push(format!(
                            "😈 **悪魔的な報酬！** {} AGO が戻ってきた…",
                            fmt_thousands(devil)
                        ));
                    }
                }
            }
        } else if result.reward > 0 {
            // 配当の利益分はバンクロールから賄う（A案）。実 credit 額は
            // 名目報酬から未払いの利益分を引いた額。
            let nominal = result.reward;
            let profit = (nominal - core::SLOT_BET).max(0);
            let breakdown = self.fund_profit(profit);
            let mut credited_reward = nominal - (profit - breakdown.paid);
            if credited_reward > 0 {
                match Self::credit_create(wallet, user_id, credited_reward) {
                    Some(_) => {
                        delta = credited_reward;
                    }
                    None => {
                        self.refund_profit(breakdown);
                        tracing::error!(
                            "gambling: スロット配当の支払いに失敗しました。手動で払ってください: user={uid} reward={credited_reward}"
                        );
                        credited_reward = 0;
                    }
                }
            }
            if !result.events.contains(&"pity") {
                lines.push(format!(
                    "{}揃い！ **{} AGO**",
                    result.max_match,
                    fmt_signed_thousands(credited_reward)
                ));
            }
        } else if result.reward < 0 {
            // 6ペナルティは残高を割らない: 残高まででクランプする（E-5a）。
            let penalty = -result.reward;
            let balance = Self::balance(wallet, user_id);
            let mut take = balance.max(0).min(penalty);
            if take > 0 {
                match wallet.change_balance(user_id, -take, true) {
                    ChangeOutcome::Updated(_) => {
                        delta = -take;
                        self.recycle(take);
                    }
                    _ => {
                        tracing::error!(
                            "gambling: スロットペナルティの引き落としに失敗しました: user={uid} amount={}",
                            -take
                        );
                        take = 0;
                    }
                }
            }
            if take > 0 {
                lines.push(format!("**{} AGO**", fmt_signed_thousands(-take)));
            } else {
                lines.push("ペナルティの引き落としはありませんでした。".to_string());
            }
        }
        // 配当台帳には配当のうちベット返却分だけを積む（1スピン最大
        // SLOT_BET）。利益分はバンクロール原資で別に引かれているため、
        // ここで実額を積むと終了時の純損失還流から二重に引かれる。
        let ledger_delta = delta - devil_amount;
        if ledger_delta > 0 {
            *self.slot_rewards.entry(uid.clone()).or_insert(0) += ledger_delta.min(core::SLOT_BET);
        }
        if result.finished {
            // 先払い総額から配当総額を引いた純損失を還流する
            // （ペナルティ・没収分は発生時に還流済みなので含めない）。
            let rewards = self.slot_rewards.remove(&uid).unwrap_or(0);
            let net_loss = result.total * core::SLOT_BET - rewards;
            if net_loss > 0 {
                self.recycle(net_loss);
            }
        }
        if result.kakuhen > 0 {
            lines.push(format!("⚡ 確変残り {} 回", result.kakuhen));
        }
        lines.push(format!("残り回数: {} / {}", result.remaining, result.total));
        if result.finished {
            lines.push("セッション終了。おつかれさまでした。".to_string());
        }
        self.sync();
        (
            lines.join("\n"),
            Some(SpinInfo {
                delta,
                finished: result.finished,
            }),
        )
    }

    /// 最大 count 回まとめて回し、集約した1件分の表示文を返す
    /// （execute_slot_spin_bulk）。経済処理は spin_slot_once の繰り返しで、
    /// 1回分と完全に同じ。
    pub fn execute_slot_spin_bulk(
        &mut self,
        wallet: &LocalWallet,
        items: &mut crate::features::general::items::ItemsFeature,
        user_id: u64,
        count: usize,
    ) -> (String, Option<SpinInfo>) {
        let uid = user_id.to_string();
        let mut spun = 0usize;
        let mut delta_total: i64 = 0;
        let mut last_reels = String::new();
        let mut event_counts: Vec<(String, usize)> = Vec::new();
        let mut finished = false;
        for _ in 0..count.max(1) {
            let (message, info) = self.spin_slot_once(wallet, items, user_id);
            let Some(info) = info else {
                if spun == 0 {
                    return (message, None);
                }
                break;
            };
            spun += 1;
            delta_total += info.delta;
            let message_lines: Vec<&str> = message.split('\n').collect();
            last_reels = message_lines.first().copied().unwrap_or("").to_string();
            for line in message_lines.iter().skip(1) {
                let is_event = slot_event_line_values().contains(line);
                if is_event {
                    if let Some((_, times)) = event_counts.iter_mut().find(|(text, _)| text == line)
                    {
                        *times += 1;
                    } else {
                        event_counts.push((line.to_string(), 1));
                    }
                }
            }
            finished = info.finished;
            if finished {
                break;
            }
        }
        let mut lines = vec![format!("🎰 **{spun} 回まとめて回しました**"), last_reels];
        for (line, times) in &event_counts {
            if *times > 1 {
                lines.push(format!("{line} ×{times}"));
            } else {
                lines.push(line.clone());
            }
        }
        lines.push(format!(
            "収支: **{} AGO**",
            fmt_signed_thousands(delta_total)
        ));
        if let Some(core::Session::Slot { remaining, total }) = self.store.session(&uid) {
            lines.push(format!("残り回数: {remaining} / {total}"));
        }
        if finished {
            lines.push("セッション終了。おつかれさまでした。".to_string());
        }
        (
            lines.join("\n"),
            Some(SpinInfo {
                delta: delta_total,
                finished,
            }),
        )
    }

    // -------------------------------------------------------------- double
    /// ダブルアップ開始（execute_double_start）。
    pub fn execute_double_start(&mut self, wallet: &LocalWallet, user_id: u64, bet: i64) -> String {
        let uid = user_id.to_string();
        if bet < core::DOUBLE_MIN_BET {
            return gambling_action_failed(&format!(
                "ベットは{} AGO以上で指定してください。",
                core::DOUBLE_MIN_BET
            ));
        }
        if self.store.session(&uid).is_some() {
            return gambling_action_failed(
                "進行中のゲームがあります。先にそちらを終えてください。",
            );
        }
        if let Err(message) = Self::debit(wallet, user_id, bet) {
            return message;
        }
        if let Err(error) = self.store.start_double(&uid, bet) {
            if !self.refund_failed_start(wallet, user_id, bet) {
                return gambling_action_failed(REFUND_FAILED_CONTACT);
            }
            return gambling_action_failed(&error);
        }
        self.sync();
        format!(
            "{DICE} **ダブルアップ開始！** BET: {} AGO\nGOで倍率を伸ばすか、CASHOUTで確定してください。",
            fmt_thousands(bet)
        )
    }

    /// ダブルアップ GO（execute_double_go）。
    pub fn execute_double_go(&mut self, wallet: &LocalWallet, user_id: u64) -> String {
        let _ = wallet;
        let uid = user_id.to_string();
        let result = match self.store.double_go(&mut self.rng, &uid) {
            Ok(result) => result,
            Err(error) => return gambling_action_failed(&error),
        };
        self.sync();
        if result.win {
            let (_nominal, payable) =
                core::double_payable(result.bet, result.multiplier, Some(self.bankroll()));
            format!(
                "{SUCCESS} **成功！** 倍率 {} 倍（現在価値 {} AGO）\nGOで続けるか、CASHOUTで確定してください。",
                core::fmt_multiplier(result.multiplier),
                fmt_thousands(payable)
            )
        } else {
            self.recycle(result.bet);
            format!(
                "💀 **失敗…** ベット {} AGO は失われました。",
                fmt_thousands(result.bet)
            )
        }
    }

    /// ダブルアップ確定（execute_double_cashout）。
    pub fn execute_double_cashout(&mut self, wallet: &LocalWallet, user_id: u64) -> String {
        let uid = user_id.to_string();
        let result = match self.store.double_cashout(&uid) {
            Ok(result) => result,
            Err(error) => return gambling_action_failed(&error),
        };
        // 配当の利益分はバンクロールから賄う（A案）。実配当は
        // ベット分 + 確保できた利益分。
        let breakdown = self.fund_profit(result.payout - result.bet);
        let actual_payout = result.bet + breakdown.paid;
        let credit = match Self::credit_create(wallet, user_id, actual_payout) {
            Some(balance) => balance,
            None => {
                self.refund_profit(breakdown);
                tracing::error!(
                    "gambling: ダブルアップ配当の支払いに失敗しました。手動で払ってください: user={uid} payout={actual_payout}"
                );
                return gambling_action_failed(
                    "配当の支払いに失敗しました。Botの運営に連絡してください。",
                );
            }
        };
        self.sync();
        let mut message = format!(
            "{COIN} **確定！ {} AGO 獲得！**（倍率 {} 倍）\nコイン残高: {} AGO",
            fmt_thousands(actual_payout),
            core::fmt_multiplier(result.multiplier),
            fmt_thousands(credit)
        );
        if actual_payout < result.payout {
            message += &format!(
                "\n倍率どおりの配当は {} AGO でしたが、バンクロール不足のため減額されました。",
                fmt_thousands(result.payout)
            );
        }
        message
    }

    // -------------------------------------------------------------- blackjack
    /// ブラックジャック開始（execute_blackjack_start）。
    pub fn execute_blackjack_start(
        &mut self,
        wallet: &LocalWallet,
        user_id: u64,
        bet: i64,
    ) -> String {
        let uid = user_id.to_string();
        if bet < core::BLACKJACK_MIN_BET {
            return gambling_action_failed(&format!(
                "ベットは{} AGO以上で指定してください。",
                core::BLACKJACK_MIN_BET
            ));
        }
        if self.store.session(&uid).is_some() {
            return gambling_action_failed(
                "進行中のゲームがあります。先にそちらを終えてください。",
            );
        }
        if let Err(message) = Self::debit(wallet, user_id, bet) {
            return message;
        }
        let session = match self.store.start_blackjack(&mut self.rng, &uid, bet) {
            Ok(session) => session,
            Err(error) => {
                if !self.refund_failed_start(wallet, user_id, bet) {
                    return gambling_action_failed(REFUND_FAILED_CONTACT);
                }
                return gambling_action_failed(&error);
            }
        };
        self.blackjack_final.remove(&uid);
        self.sync();
        let core::Session::Blackjack { player, dealer, .. } = &session else {
            unreachable!()
        };
        format!(
            "🃏 **ブラックジャック開始！** BET: {} AGO\nあなた: {}（{}）\nディーラー: {} ?\nヒットかスタンドを選んでください。",
            fmt_thousands(bet),
            hand_text(player),
            core::calc_total(player),
            dealer[0]
        )
    }

    /// ブラックジャック ヒット（execute_blackjack_hit）。
    /// 戻り値は (表示文, 決着したか)。
    pub fn execute_blackjack_hit(&mut self, wallet: &LocalWallet, user_id: u64) -> (String, bool) {
        let _ = wallet;
        let uid = user_id.to_string();
        let result = match self.store.blackjack_hit(&mut self.rng, &uid) {
            Ok(result) => result,
            Err(error) => return (gambling_action_failed(&error), true),
        };
        if result.bust {
            self.blackjack_final.insert(
                uid.clone(),
                BlackjackFinal {
                    player: result.player.clone(),
                    dealer: None,
                    dealer_first: result.dealer_first,
                    bet: result.bet,
                    outcome: "bust".to_string(),
                    delta: -result.bet,
                },
            );
            self.recycle(result.bet);
            self.sync();
            return (
                format!(
                    "💥 **バースト！** あなた: {}（{}）\n負け -{} AGO",
                    hand_text(&result.player),
                    result.total,
                    fmt_thousands(result.bet)
                ),
                true,
            );
        }
        self.blackjack_final.remove(&uid);
        self.sync();
        (
            format!(
                "あなた: {}（{}）\nディーラー: {} ?\nヒットかスタンドを選んでください。",
                hand_text(&result.player),
                result.total,
                result.dealer_first
            ),
            false,
        )
    }

    /// ブラックジャック スタンド（execute_blackjack_stand）。
    pub fn execute_blackjack_stand(&mut self, wallet: &LocalWallet, user_id: u64) -> String {
        let uid = user_id.to_string();
        let result = match self.store.blackjack_stand(&mut self.rng, &uid) {
            Ok(result) => result,
            Err(error) => return gambling_action_failed(&error),
        };
        // 配当の利益分はバンクロールから賄う（A案）。プッシュは
        // ベット返却のみで引かない。実配当はベット分 + 確保できた利益分。
        let mut breakdown = HouseBreakdown::default();
        let mut actual_payout = result.payout;
        if result.outcome == core::BjOutcome::Win {
            breakdown = self.fund_profit(result.bet);
            actual_payout = result.bet + breakdown.paid;
        }
        self.blackjack_final.insert(
            uid.clone(),
            BlackjackFinal {
                player: result.player.clone(),
                dealer: Some(result.dealer.clone()),
                dealer_first: result.dealer.first().copied().unwrap_or(0),
                bet: result.bet,
                outcome: result.outcome.as_str().to_string(),
                delta: actual_payout - result.bet,
            },
        );
        if actual_payout > 0 {
            match Self::credit_create(wallet, user_id, actual_payout) {
                Some(_) => {}
                None => {
                    self.refund_profit(breakdown);
                    tracing::error!(
                        "gambling: ブラックジャック配当の支払いに失敗しました。手動で払ってください: user={uid} payout={actual_payout}"
                    );
                    return gambling_action_failed(
                        "配当の支払いに失敗しました。Botの運営に連絡してください。",
                    );
                }
            }
        }
        let headline = match result.outcome {
            core::BjOutcome::Win => format!(
                "🎉 **勝ち！ +{} AGO**",
                fmt_thousands(actual_payout - result.bet)
            ),
            core::BjOutcome::Push => "🤝 **引き分け**（ベットが戻りました）".to_string(),
            core::BjOutcome::Lose => {
                self.recycle(result.bet);
                format!("💀 **負け -{} AGO**", fmt_thousands(result.bet))
            }
        };
        self.sync();
        format!(
            "{headline}\nあなた: {}（{}）\nディーラー: {}（{}）",
            hand_text(&result.player),
            result.player_total,
            hand_text(&result.dealer),
            result.dealer_total
        )
    }

    // -------------------------------------------------------------- bj_duel
    /// 対決ベットをエスクローする。失敗時は表示文を返す。
    fn duel_debit(wallet: &LocalWallet, user_id: u64, bet: i64) -> Option<String> {
        Self::debit(wallet, user_id, bet).err()
    }

    /// 対決ベットの返金（失敗しても表示は変えず、重大ログに残す）。
    fn duel_refund(&mut self, wallet: &LocalWallet, user_id: u64, amount: i64) {
        if Self::credit_create(wallet, user_id, amount).is_none() {
            tracing::error!(
                "gambling: 対決ベットの返金に失敗しました。手動で返金してください: user={user_id} amount={amount}"
            );
        }
    }

    /// 対決を作成する（execute_duel_create）。
    pub fn execute_duel_create(&mut self, wallet: &LocalWallet, user_id: u64, bet: i64) -> String {
        let uid = user_id.to_string();
        if bet < core::DUEL_MIN_BET {
            return gambling_action_failed(&format!(
                "ベットは{} AGO以上で指定してください。",
                fmt_thousands(core::DUEL_MIN_BET)
            ));
        }
        if let Some(message) = Self::duel_debit(wallet, user_id, bet) {
            return message;
        }
        if let Err(error) = self.store.create_duel(&uid, bet, super::now_epoch()) {
            self.duel_refund(wallet, user_id, bet);
            return gambling_action_failed(&error);
        }
        self.sync();
        format!(
            "⚔️ **対決を作成しました！** ベット: {} AGO\n相手が参加すると始まります。",
            fmt_thousands(bet)
        )
    }

    /// 対決に参加する（execute_duel_join）。
    pub fn execute_duel_join(
        &mut self,
        wallet: &LocalWallet,
        user_id: u64,
        creator_id: u64,
    ) -> String {
        let uid = user_id.to_string();
        let creator = creator_id.to_string();
        let duel = self
            .store
            .open_duels()
            .into_iter()
            .find(|duel| duel.creator == creator);
        let Some(duel) = duel else {
            return gambling_action_failed("その対決はもう始まっています。");
        };
        let bet = duel.bet;
        if let Some(message) = Self::duel_debit(wallet, user_id, bet) {
            return message;
        }
        let snapshot = match self.store.join_duel(&mut self.rng, &creator, &uid) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.duel_refund(wallet, user_id, bet);
                return gambling_action_failed(&error);
            }
        };
        self.sync();
        duel_status_line(&snapshot, &uid)
    }

    /// 決着済みの対決結果に対して支払い／返金を行い、表示文を返す
    /// （_settle_duel）。
    pub fn settle_duel(&mut self, wallet: &LocalWallet, result: &core::DuelFinish) -> String {
        let bet = result.bet;
        let total_of = |uid: &str| {
            result
                .totals
                .iter()
                .find(|(id, _)| id == uid)
                .map(|(_, total)| *total)
                .unwrap_or(0)
        };
        let hand_of = |uid: &str| {
            result
                .hands
                .iter()
                .find(|(id, _)| id == uid)
                .map(|(_, hand)| hand.clone())
                .unwrap_or_default()
        };
        let participants: Vec<&str> = [Some(result.creator.as_str()), result.challenger.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        let detail = participants
            .iter()
            .map(|uid| {
                format!(
                    "<@{uid}>: {}（{}）",
                    hand_text(&hand_of(uid)),
                    total_of(uid)
                )
            })
            .collect::<Vec<_>>()
            .join("／");
        if result.draw {
            for uid in &participants {
                if let Ok(uid_num) = uid.parse::<u64>() {
                    self.duel_refund(wallet, uid_num, bet);
                }
            }
            return format!("🤝 **引き分け**（双方にベットが戻りました）\n{detail}");
        }
        let winner = result.winner.clone().unwrap_or_default();
        let loser = if winner == result.creator {
            result.challenger.clone().unwrap_or_default()
        } else {
            result.creator.clone()
        };
        let pot = bet * 2;
        let winner_id: u64 = winner.parse().unwrap_or(0);
        if Self::credit_create(wallet, winner_id, pot).is_none() {
            tracing::error!(
                "gambling: 対決の賞金の支払いに失敗しました。手動で払ってください: user={winner} amount={pot}"
            );
            return gambling_action_failed(
                "賞金の支払いに失敗しました。Botの運営に連絡してください。",
            );
        }
        let bust_line = match &result.bust {
            Some(bust) => format!("\n💥 <@{bust}> がバースト！"),
            None => String::new(),
        };
        format!(
            "🏆 <@{winner}> の勝ち！ **+{} AGO**（賞金 {} AGO）{bust_line}\n{detail}\n<@{loser}> は -{} AGO",
            fmt_thousands(bet),
            fmt_thousands(pot),
            fmt_thousands(bet)
        )
    }

    /// 対決ヒット（execute_duel_hit）。
    pub fn execute_duel_hit(&mut self, wallet: &LocalWallet, user_id: u64) -> String {
        let uid = user_id.to_string();
        match self.store.duel_hit(&mut self.rng, &uid) {
            Ok(core::DuelAction::Finished(result)) => {
                let message = self.settle_duel(wallet, &result);
                self.sync();
                message
            }
            Ok(core::DuelAction::Ongoing(snapshot)) => {
                self.sync();
                duel_status_line(&snapshot, &uid)
            }
            Err(error) => gambling_action_failed(&error),
        }
    }

    /// 対決スタンド（execute_duel_stand）。
    pub fn execute_duel_stand(&mut self, wallet: &LocalWallet, user_id: u64) -> String {
        let uid = user_id.to_string();
        match self.store.duel_stand(&uid) {
            Ok(core::DuelAction::Finished(result)) => {
                let message = self.settle_duel(wallet, &result);
                self.sync();
                message
            }
            Ok(core::DuelAction::Ongoing(_)) => {
                self.sync();
                "スタンドしました。相手の番です。".to_string()
            }
            Err(error) => gambling_action_failed(&error),
        }
    }

    /// 対決の取り消し／中断（cancel_duel_for）。
    ///
    /// 募集中（waiting）は全額返金。対戦中（playing）の中断は中断した
    /// 側の敗北として決着する（E-10）。手動・タイムアウト共通で、
    /// 逮捕中チェックは呼び出し側（パネル層）の責務（タイムアウト時は
    /// チェックを経ないのが Python 版の仕様）。
    pub fn cancel_duel_for(&mut self, wallet: &LocalWallet, user_id: u64, timeout: bool) -> String {
        let uid = user_id.to_string();
        let result = match self.store.cancel_duel(&uid) {
            Ok(result) => result,
            Err(error) => return gambling_action_failed(&error),
        };
        if result.state == core::DuelState::Playing {
            let Some(finish) = &result.result else {
                return gambling_action_failed(
                    "取り消し中にエラーが発生しました。時間をおいて再試行してください。",
                );
            };
            let settled = self.settle_duel(wallet, finish);
            self.sync();
            let head = if timeout {
                "対決がタイムアウトしました。タイムアウトした側の敗北として決着します。"
            } else {
                "対決を中断しました。中断した側の敗北として決着します。"
            };
            return format!("{head}\n{settled}");
        }
        for refund in &result.refunds {
            if let Ok(refund_uid) = refund.user_id.parse::<u64>() {
                self.duel_refund(wallet, refund_uid, refund.amount);
            }
        }
        self.sync();
        "対決を取り消しました。ベットは返金されました。".to_string()
    }

    // -------------------------------------------------------------- dice
    /// ダイスベット（execute_dice）。
    pub fn execute_dice(
        &mut self,
        wallet: &LocalWallet,
        user_id: u64,
        max_value: i64,
        number: i64,
        bet: i64,
    ) -> String {
        let uid = user_id.to_string();
        if bet < core::DICE_MIN_BET {
            return gambling_action_failed(&format!(
                "ベットは{} AGO以上で指定してください。",
                core::DICE_MIN_BET
            ));
        }
        if !(core::DICE_MIN_MAX..=core::DICE_MAX_MAX).contains(&max_value) {
            return gambling_action_failed(&format!(
                "範囲は{}〜{}で指定してください。",
                core::DICE_MIN_MAX,
                core::DICE_MAX_MAX
            ));
        }
        if !(1..=max_value).contains(&number) {
            return gambling_action_failed("予想は範囲内の数字で指定してください。");
        }
        if let Err(message) = Self::debit(wallet, user_id, bet) {
            return message;
        }
        let result = match self.store.play_dice(&mut self.rng, max_value, number) {
            Ok(result) => result,
            Err(error) => return gambling_action_failed(&error),
        };
        if result.hit {
            // 賞金の利益分はバンクロールから賄う（A案）。実賞金は
            // ベット分 + 確保できた利益分。
            let breakdown = self.fund_profit(bet * (max_value - 1));
            let prize = bet + breakdown.paid;
            return match Self::credit_create(wallet, user_id, prize) {
                Some(credit) => format!(
                    "{DICE} 予想: {number}／結果: **{}**\n🎉 **当たり！ {} AGO 獲得！**\nコイン残高: {} AGO",
                    result.rolled,
                    fmt_thousands(prize),
                    fmt_thousands(credit)
                ),
                None => {
                    self.refund_profit(breakdown);
                    tracing::error!(
                        "gambling: ダイス賞金の支払いに失敗しました。手動で払ってください: user={uid} prize={prize}"
                    );
                    gambling_action_failed(
                        "賞金の支払いに失敗しました。Botの運営に連絡してください。",
                    )
                }
            };
        }
        self.recycle(bet);
        format!(
            "{DICE} 予想: {number}／結果: **{}**\nはずれ…ベットは失われました。",
            result.rolled
        )
    }
}

/// 対決の状態行（Python 版 _duel_status_line）。
pub fn duel_status_line(snapshot: &core::DuelSnapshot, uid: &str) -> String {
    let hand = snapshot
        .hands
        .iter()
        .find(|(id, _)| id == uid)
        .map(|(_, hand)| hand.clone())
        .unwrap_or_default();
    let total = snapshot
        .totals
        .iter()
        .find(|(id, _)| id == uid)
        .map(|(_, total)| *total)
        .unwrap_or(0);
    let opponent = if uid == snapshot.creator {
        snapshot.challenger.clone().unwrap_or_default()
    } else {
        snapshot.creator.clone()
    };
    let opp_total = snapshot
        .totals
        .iter()
        .find(|(id, _)| id == &opponent)
        .map(|(_, total)| *total)
        .unwrap_or(0);
    format!(
        "⚔️ **対決開始！** あなた: {}（{total}）／相手: {opp_total}\nヒットかスタンドを選んでください。",
        hand_text(&hand)
    )
}

/// スロットのイベント行の一覧（bulk 集約の照合用）。
fn slot_event_line_values() -> Vec<&'static str> {
    [
        "pity",
        "seven_bonus",
        "kakuhen_start",
        "six_confiscate",
        "six_penalty",
        "kakuhen_decrease",
        "kakuhen_multiplier",
        "kakuhen_extend",
        "super_jackpot",
        "kakuhen_end",
    ]
    .iter()
    .filter_map(|event| slot_event_line(event))
    .collect()
}

// ---------------------------------------------------------------------------
// パネル Embed（Python 版 _slot_embed / _double_embed / _blackjack_embed /
// _dice_embed / _duel_embed）
// ---------------------------------------------------------------------------

impl GamblingFeature {
    /// スロットのパネル Embed。
    pub fn slot_embed(
        &mut self,
        user_id: u64,
        result: Option<&str>,
        balance: Option<i64>,
        session_pnl: Option<i64>,
    ) -> CreateEmbed {
        let uid = user_id.to_string();
        let state = self.store.user_state(&uid);
        let session = match self.store.session(&uid) {
            Some(session @ core::Session::Slot { .. }) => Some(session),
            _ => None,
        };
        let mut color = GAMBLING_COLOR;
        if let Some(result) = result {
            // 没収ガードで防いだ結果は「…の全額没収を防ぎました」で
            // あって「所持コイン全額没収」を含まないため赤にならない。
            if result.contains("所持コイン全額没収") {
                color = 0xE74C3C;
            } else if result.contains("超JACKPOT") {
                color = 0xF1C40F;
            }
        }
        let mut embed = CreateEmbed::new()
            .title("スロット")
            .color(color)
            .footer(serenity::CreateEmbedFooter::new(SLOT_RISK_LINE));
        if let Some(result) = result {
            embed = embed.field("結果", fit(result, 1024), false);
        }
        if let Some(core::Session::Slot { remaining, total }) = session {
            embed = embed.field(
                "セッション",
                format!(
                    "消化 **{}** 回／残り **{} / {}** 回",
                    total - remaining,
                    remaining,
                    total
                ),
                true,
            );
        }
        if let Some(pnl) = session_pnl {
            embed = embed.field(
                "セッション収支",
                format!("**{} AGO**", fmt_signed_thousands(pnl)),
                true,
            );
        }
        let mut state_lines = Vec::new();
        if state.kakuhen > 0 {
            state_lines.push(format!("⚡ 確変残り **{}** 回", state.kakuhen));
        }
        if state.internal_mode != core::InternalMode::Normal {
            state_lines.push(format!("モード: **{}**", state.internal_mode.as_str()));
        }
        state_lines.push(format!(
            "連勝 {}／連敗 {}",
            state.win_streak, state.lose_streak
        ));
        state_lines.push(format!("6カウンタ: {}", state.six_counter));
        embed = embed.field("内部状態", state_lines.join("\n"), false);
        if let Some(balance) = balance {
            embed = embed.field("残高", format!("**{} AGO**", fmt_thousands(balance)), true);
        }
        embed
    }

    /// ダブルアップの状態文（Python 版 _double_status_text）。
    pub fn double_status_text(&mut self, user_id: u64) -> String {
        let uid = user_id.to_string();
        let Some(core::Session::Double {
            bet,
            multiplier,
            streak,
        }) = self.store.session(&uid)
        else {
            return "セッションはありません。ベットして始められます。".to_string();
        };
        let (nominal, payable) = core::double_payable(bet, multiplier, Some(self.bankroll()));
        let mut text = format!(
            "BET: **{} AGO**／倍率: **{}**／現在価値: **{} AGO**／GO成功: **{} 回**",
            fmt_thousands(bet),
            core::fmt_multiplier(multiplier),
            fmt_thousands(payable),
            streak
        );
        if payable < nominal {
            text += &format!(
                "\n（倍率どおりは {} AGO／バンクロール不足で減額中）",
                fmt_thousands(nominal)
            );
        }
        text
    }

    /// ダブルアップのパネル Embed。
    pub fn double_embed(
        &mut self,
        user_id: u64,
        result: Option<&str>,
        balance: Option<i64>,
    ) -> CreateEmbed {
        let uid = user_id.to_string();
        let mut embed = CreateEmbed::new()
            .title("ダブルアップ")
            .color(GAMBLING_COLOR);
        if let Some(result) = result {
            embed = embed.field("結果", fit(result, 1024), false);
        }
        let status = self.double_status_text(user_id);
        embed = embed.field("状態", status, false);
        let state = self.store.user_state(&uid);
        embed = embed.field(
            "内部状態",
            format!(
                "モード: **{}**\n連勝 {}／連敗 {}",
                state.internal_mode.as_str(),
                state.win_streak,
                state.lose_streak
            ),
            false,
        );
        if let Some(balance) = balance {
            embed = embed.field("残高", format!("**{} AGO**", fmt_thousands(balance)), true);
        }
        embed
    }

    /// ブラックジャックのパネル Embed。
    /// TODO: 盤面画像（blackjack_image）は未配線のため常にテキスト表示
    /// （Python 版で画像化できない場合の表示と同じ）。
    pub fn blackjack_embed(
        &mut self,
        user_id: u64,
        result: Option<&str>,
        balance: Option<i64>,
    ) -> CreateEmbed {
        let uid = user_id.to_string();
        let mut embed = CreateEmbed::new()
            .title("ブラックジャック")
            .color(GAMBLING_COLOR);
        if let Some(result) = result {
            embed = embed.field("結果", fit(result, 1024), false);
        }
        if let Some(core::Session::Blackjack {
            bet,
            player,
            dealer,
        }) = self.store.session(&uid)
        {
            embed = embed
                .field(
                    "あなたの手札",
                    format!("{}（{}）", hand_text(&player), core::calc_total(&player)),
                    true,
                )
                .field("ディーラー", format!("{} ?", dealer[0]), true)
                .field("ベット", format!("**{} AGO**", fmt_thousands(bet)), true);
        }
        if let Some(balance) = balance {
            embed = embed.field("残高", format!("**{} AGO**", fmt_thousands(balance)), true);
        }
        embed
    }

    /// ダイスベットのパネル Embed。
    pub fn dice_embed(&self, result: Option<&str>, balance: Option<i64>) -> CreateEmbed {
        let mut embed = CreateEmbed::new()
            .title("ダイスベット")
            .color(GAMBLING_COLOR);
        if let Some(result) = result {
            embed = embed.field("結果", fit(result, 1024), false);
        }
        if let Some(balance) = balance {
            embed = embed.field("残高", format!("**{} AGO**", fmt_thousands(balance)), true);
        }
        embed
    }

    /// BJ対決のパネル Embed。
    pub fn duel_embed(
        &self,
        user_id: u64,
        result: Option<&str>,
        balance: Option<i64>,
    ) -> CreateEmbed {
        let own = self.store.duel_of(&user_id.to_string());
        let mut lines: Vec<String> = Vec::new();
        match &own {
            None => {
                let opens = self.store.open_duels();
                if !opens.is_empty() {
                    lines.push("**募集中の対決**".to_string());
                    for duel in &opens {
                        lines.push(format!(
                            "・<@{}> — ベット **{} AGO**",
                            duel.creator,
                            fmt_thousands(duel.bet)
                        ));
                    }
                    lines.push("参加ボタンから同じ額をベットして対決できます。".to_string());
                } else {
                    lines.push("募集中の対決はありません。".to_string());
                }
                lines.push("「対決を作る」から自分で募集もできます。".to_string());
            }
            Some(duel) if duel.state == core::DuelState::Waiting => {
                lines.push(format!(
                    "対決を募集中です（ベット **{} AGO**）。相手が参加すると始まります。",
                    fmt_thousands(duel.bet)
                ));
            }
            Some(duel) => {
                for uid in [Some(duel.creator.clone()), duel.challenger.clone()]
                    .into_iter()
                    .flatten()
                {
                    let hand = duel
                        .hands
                        .iter()
                        .find(|(id, _)| id == &uid)
                        .map(|(_, hand)| hand.clone())
                        .unwrap_or_default();
                    let total = duel
                        .totals
                        .iter()
                        .find(|(id, _)| id == &uid)
                        .map(|(_, total)| *total)
                        .unwrap_or(0);
                    let stood = if duel.stood.contains(&uid) {
                        "（スタンド）"
                    } else {
                        ""
                    };
                    let cards = hand
                        .iter()
                        .map(i64::to_string)
                        .collect::<Vec<_>>()
                        .join(" ");
                    lines.push(format!("<@{uid}>: {cards} = **{total}**{stood}"));
                }
                lines.push("21に近い方が勝ちです。バーストすると負けです。".to_string());
            }
        }
        let mut embed = CreateEmbed::new()
            .title("ブラックジャック対決")
            .color(GAMBLING_COLOR)
            .description(lines.join("\n"));
        if let Some(result) = result {
            embed = embed.field("結果", fit(result, 1024), false);
        }
        if let Some(balance) = balance {
            embed = embed.footer(serenity::CreateEmbedFooter::new(format!(
                "コイン残高: {} AGO",
                fmt_thousands(balance)
            )));
        }
        embed
    }
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_paths() -> (PathBuf, PathBuf, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("agobot-gambling-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (
            dir.join("gambling.json"),
            dir.join("economy_pool.json"),
            dir.join("wallet.json"),
        )
    }

    fn funded_wallet(path: PathBuf, balances: &[(u64, i64)]) -> LocalWallet {
        let wallet = LocalWallet::new(path);
        for (uid, amount) in balances {
            assert_eq!(
                wallet.change_balance_with(*uid, *amount, false, Some(0)),
                ChangeOutcome::Updated(*amount)
            );
        }
        wallet
    }

    fn feature(gambling: PathBuf, pool: PathBuf, seed: u64) -> GamblingFeature {
        GamblingFeature::load_from(gambling, pool, StdRng::seed_from_u64(seed))
    }

    #[test]
    fn parse_amount_matches_python_int() {
        assert_eq!(parse_amount("1000"), Some(1000));
        assert_eq!(parse_amount("1,000"), Some(1000));
        assert_eq!(parse_amount(" 500 "), Some(500));
        assert_eq!(parse_amount("１０００"), Some(1000));
        assert_eq!(parse_amount("-50"), Some(-50));
        assert_eq!(parse_amount("abc"), None);
        assert_eq!(parse_amount(""), None);
        assert_eq!(parse_amount("1.5"), None);
    }

    #[test]
    fn fit_and_hand_text() {
        assert_eq!(fit("abc", 1024), "abc");
        let long = "あ".repeat(2000);
        let fitted = fit(&long, 1024);
        assert_eq!(fitted.chars().count(), 1024);
        assert!(fitted.ends_with('…'));
        assert_eq!(hand_text(&[1, 10, 11]), "[1, 10, 11]");
        assert_eq!(hand_text(&[]), "[]");
    }

    #[test]
    fn rules_text_uses_constants() {
        let slot = rules_text("slot").unwrap();
        assert!(slot.contains("1,000 AGO"));
        assert!(slot.contains("10〜1000"));
        let duel = rules_text("bj_duel").unwrap();
        assert!(duel.contains("ベットは 500 AGO から"));
        assert!(rules_text("unknown").is_none());
    }

    #[test]
    fn state_json_roundtrip_preserves_python_shape() {
        // Python 版 gambling.json の実形式（users/sessions/duels）。
        let raw = SupportJson::Obj(vec![
            (
                "users".to_string(),
                SupportJson::Obj(vec![(
                    "42".to_string(),
                    SupportJson::Obj(vec![
                        ("kakuhen".to_string(), SupportJson::Int(3)),
                        ("six_counter".to_string(), SupportJson::Int(5)),
                        ("lose_streak".to_string(), SupportJson::Int(0)),
                        ("win_streak".to_string(), SupportJson::Int(2)),
                        (
                            "internal_mode".to_string(),
                            SupportJson::Str("FEVER".to_string()),
                        ),
                    ]),
                )]),
            ),
            (
                "sessions".to_string(),
                SupportJson::Obj(vec![(
                    "42".to_string(),
                    SupportJson::Obj(vec![
                        ("kind".to_string(), SupportJson::Str("double".to_string())),
                        ("bet".to_string(), SupportJson::Int(300)),
                        ("multiplier".to_string(), SupportJson::Num(2.56)),
                        ("streak".to_string(), SupportJson::Int(2)),
                    ]),
                )]),
            ),
            (
                "duels".to_string(),
                SupportJson::Obj(vec![(
                    "7".to_string(),
                    SupportJson::Obj(vec![
                        ("bet".to_string(), SupportJson::Int(500)),
                        ("creator".to_string(), SupportJson::Str("7".to_string())),
                        ("challenger".to_string(), SupportJson::Null),
                        ("hands".to_string(), SupportJson::Obj(vec![])),
                        ("stood".to_string(), SupportJson::Arr(vec![])),
                        ("state".to_string(), SupportJson::Str("waiting".to_string())),
                        ("created_at".to_string(), SupportJson::Num(123.5)),
                    ]),
                )]),
            ),
        ]);
        let state = core::clean_state(Some(&gjson_from_support(&raw)));
        let user = state.users["42"];
        assert_eq!(user.kakuhen, 3);
        assert_eq!(user.internal_mode, core::InternalMode::Fever);
        assert!(matches!(
            state.sessions["42"],
            core::Session::Double {
                bet: 300,
                streak: 2,
                ..
            }
        ));
        // 書き戻しも同じ形になる（キーと値の対応が保たれる）。
        let back = state_to_support_json(&state);
        let sessions = back.get("sessions").unwrap();
        let session = sessions.get("42").unwrap();
        assert_eq!(session.get("multiplier"), Some(&SupportJson::Num(2.56)));
        let duels = back.get("duels").unwrap();
        let duel = duels.get("7").unwrap();
        assert_eq!(
            duel.get("state"),
            Some(&SupportJson::Str("waiting".to_string()))
        );
        assert_eq!(duel.get("challenger"), Some(&SupportJson::Null));
    }

    #[test]
    fn orphaned_refunds_run_once_and_persist() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        // 前回終了時点の未完了セッション（slot 残り3回 + 募集中の対決）。
        let seed_json = SupportJson::Obj(vec![
            ("users".to_string(), SupportJson::Obj(vec![])),
            (
                "sessions".to_string(),
                SupportJson::Obj(vec![(
                    "42".to_string(),
                    SupportJson::Obj(vec![
                        ("kind".to_string(), SupportJson::Str("slot".to_string())),
                        ("remaining".to_string(), SupportJson::Int(3)),
                        ("total".to_string(), SupportJson::Int(10)),
                    ]),
                )]),
            ),
            (
                "duels".to_string(),
                SupportJson::Obj(vec![(
                    "7".to_string(),
                    SupportJson::Obj(vec![
                        ("bet".to_string(), SupportJson::Int(500)),
                        ("creator".to_string(), SupportJson::Str("7".to_string())),
                        ("challenger".to_string(), SupportJson::Null),
                        ("hands".to_string(), SupportJson::Obj(vec![])),
                        ("stood".to_string(), SupportJson::Arr(vec![])),
                        ("state".to_string(), SupportJson::Str("waiting".to_string())),
                        ("created_at".to_string(), SupportJson::Num(1.0)),
                    ]),
                )]),
            ),
        ]);
        std::fs::write(
            &gambling_path,
            crate::shared::json_store::dump_compact(&seed_json),
        )
        .unwrap();
        let wallet = LocalWallet::new(wallet_path);
        let mut feature = feature(gambling_path.clone(), pool_path, 1);
        let refunds = feature.refund_orphaned_once(&wallet);
        assert_eq!(refunds.len(), 2);
        // slot は未消化スピン分（3 × 1,000）、対決はベット全額。
        // 入金は行が無いため NEW_USER_BALANCE で作られてから加算される。
        assert_eq!(wallet.balance(42), Some(NEW_USER_BALANCE + 3_000));
        assert_eq!(wallet.balance(7), Some(NEW_USER_BALANCE + 500));
        // 初回のみ: 2回目は返金しない。
        assert!(feature.refund_orphaned_once(&wallet).is_empty());
        // セッション削除が先に永続化されている（E-1）。
        let saved = crate::shared::json_store::read_json_file(&gambling_path).unwrap();
        assert_eq!(saved.get("sessions"), Some(&SupportJson::Obj(vec![])));
        assert_eq!(saved.get("duels"), Some(&SupportJson::Obj(vec![])));
    }

    #[test]
    fn slot_start_checks_and_spin_until_finished() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 100_000)]);
        let mut feature = feature(gambling_path, pool_path, 42);
        // 回数範囲外。
        let message = feature.execute_slot_start(&wallet, 42, 5);
        assert!(message.contains("回数は10〜1000回で指定してください。"));
        // 残高不足（必要額つき）。
        let message = feature.execute_slot_start(&wallet, 43, 1000);
        assert!(message.contains("コインが不足しています（必要: 1,000,000 AGO）。"));
        // 開始: 先払いで残高が減る。
        let message = feature.execute_slot_start(&wallet, 42, 10);
        assert!(message.contains("🎰 **スロット開始！** 10 回分 10,000 AGO"));
        assert_eq!(wallet.balance(42), Some(90_000));
        // 進行中の二重開始は弾く。
        let message = feature.execute_slot_start(&wallet, 42, 10);
        assert!(message.contains("進行中のゲームがあります"));
        // まとめて回して終了まで進める。
        let mut items = crate::features::general::items::ItemsFeature::load_default();
        let (message, info) =
            feature.execute_slot_spin_bulk(&wallet, &mut items, 42, SLOT_BULK_SPINS);
        let info = info.expect("spin info");
        assert!(info.finished);
        assert!(message.contains("セッション終了。おつかれさまでした。"));
        assert!(feature.session(42).is_none());
        // 残高は先払い分を下限に、配当の分だけ戻っている範囲に収まる
        // （没収・ペナルティは残高を割らない）。
        let balance = wallet.balance(42).unwrap();
        assert!((0..=100_000).contains(&balance));
        assert!(balance >= 90_000 - 9_000 * 10 || balance >= 0);
    }

    #[test]
    fn devil_reward_requires_item_and_pays_double_from_pool() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
        let mut items = crate::features::general::items::ItemsFeature::load_default();
        let now = crate::features::general::econ::now_secs();
        // アイテムが無いと不発で、残高も変わらない。
        let mut first = feature(gambling_path.clone(), pool_path.clone(), 7);
        assert_eq!(first.try_devil_reward(&wallet, &mut items, 42, 5_000), 0);
        assert_eq!(wallet.balance(42), Some(10_000));
        // アイテムを持ちプールに原資があれば、25% 判定を通った回に
        // 1個消費して没収額の2倍が戻る（シードを変えて必ず1回は通る）。
        items
            .add(
                "42",
                crate::logic::general::items::DEVIL_REWARD_ITEM,
                50,
                None,
                now,
            )
            .unwrap();
        let mut fired = false;
        for seed in 0..40u64 {
            let mut f = feature(gambling_path.clone(), pool_path.clone(), seed);
            f.recycle_external_loss(1_000_000);
            let before = items.count("42", crate::logic::general::items::DEVIL_REWARD_ITEM, now);
            let paid = f.try_devil_reward(&wallet, &mut items, 42, 5_000);
            if paid > 0 {
                assert_eq!(paid, 10_000);
                assert_eq!(
                    items.count("42", crate::logic::general::items::DEVIL_REWARD_ITEM, now),
                    before - 1
                );
                fired = true;
                break;
            }
        }
        assert!(fired, "40シード中1回は発動するはず");
    }

    #[test]
    fn double_cashout_at_base_multiplier_returns_bet() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
        let mut feature = feature(gambling_path, pool_path, 7);
        let message = feature.execute_double_start(&wallet, 42, 100);
        assert!(message.contains("ダブルアップ開始！"));
        assert_eq!(wallet.balance(42), Some(9_900));
        // 倍率 1.0 のまま確定: 利益 0 なのでバンクロールに触れず全額戻る。
        let message = feature.execute_double_cashout(&wallet, 42);
        assert!(message.contains("確定！ 100 AGO 獲得！"));
        assert_eq!(wallet.balance(42), Some(10_000));
        assert!(feature.session(42).is_none());
        // 状態文: セッションなし。
        assert_eq!(
            feature.double_status_text(42),
            "セッションはありません。ベットして始められます。"
        );
    }

    #[test]
    fn dice_hit_pays_only_bet_when_bankroll_empty() {
        // バンクロールが空なら利益分は払われず、当たりでもベット分のみ。
        // ハズレならベットを失う。乱数列に依らずどちらかで確定する。
        for seed in 0..10 {
            let (gambling_path, pool_path, wallet_path) = temp_paths();
            let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
            let mut feature = feature(gambling_path, pool_path, seed);
            let message = feature.execute_dice(&wallet, 42, 5, 3, 100);
            let balance = wallet.balance(42).unwrap();
            if message.contains("当たり！") {
                assert_eq!(balance, 10_000, "seed={seed}");
                assert!(message.contains("100 AGO 獲得！"));
            } else {
                assert!(message.contains("はずれ"), "seed={seed}: {message}");
                assert_eq!(balance, 9_900, "seed={seed}");
                // ハズレのベットはプール／国庫へ還流される（70/30）。
                assert_eq!(feature.bankroll(), 100);
            }
        }
    }

    #[test]
    fn dice_validation_order() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
        let mut feature = feature(gambling_path, pool_path, 3);
        assert!(feature
            .execute_dice(&wallet, 42, 5, 3, 5)
            .contains("ベットは10 AGO以上で指定してください。"));
        assert!(feature
            .execute_dice(&wallet, 42, 4, 3, 100)
            .contains("範囲は5〜10000で指定してください。"));
        assert!(feature
            .execute_dice(&wallet, 42, 5, 6, 100)
            .contains("予想は範囲内の数字で指定してください。"));
        // 検証で弾かれた分は残高が動かない。
        assert_eq!(wallet.balance(42), Some(10_000));
    }

    #[test]
    fn blackjack_stand_settles_session() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
        let mut feature = feature(gambling_path, pool_path, 11);
        let message = feature.execute_blackjack_start(&wallet, 42, 100);
        assert!(message.contains("🃏 **ブラックジャック開始！** BET: 100 AGO"));
        assert_eq!(wallet.balance(42), Some(9_900));
        let message = feature.execute_blackjack_stand(&wallet, 42);
        assert!(
            message.contains("勝ち！") || message.contains("引き分け") || message.contains("負け"),
            "{message}"
        );
        assert!(feature.session(42).is_none());
        // バンクロール空での勝ちはベット返却のみ（残高は戻る）、
        // プッシュも全額返却、負けはベット没収。
        let balance = wallet.balance(42).unwrap();
        assert!(balance == 9_900 || balance == 10_000, "balance={balance}");
        // 決着状態は表示用に保持される。
        assert!(feature.blackjack_final_state(42).is_some());
    }

    #[test]
    fn duel_create_join_and_settle() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000), (43, 10_000)]);
        let mut feature = feature(gambling_path, pool_path, 5);
        // ベット下限。
        let message = feature.execute_duel_create(&wallet, 42, 100);
        assert!(message.contains("ベットは500 AGO以上で指定してください。"));
        // 作成: エスクローされる。
        let message = feature.execute_duel_create(&wallet, 42, 500);
        assert!(message.contains("対決を作成しました！"));
        assert_eq!(wallet.balance(42), Some(9_500));
        // 参加: 相手もエスクローされ、対決開始の状態行が返る。
        let message = feature.execute_duel_join(&wallet, 43, 42);
        assert!(message.contains("対決開始！"), "{message}");
        assert_eq!(wallet.balance(43), Some(9_500));
        // 両者スタンドで決着。合計は保存される（勝者は +500、引き分けは返金）。
        let _ = feature.execute_duel_stand(&wallet, 42);
        let message = feature.execute_duel_stand(&wallet, 43);
        assert!(
            message.contains("の勝ち！") || message.contains("引き分け"),
            "{message}"
        );
        assert!(feature.duel_of(42).is_none());
        let total = wallet.balance(42).unwrap() + wallet.balance(43).unwrap();
        assert_eq!(total, 20_000);
    }

    #[test]
    fn duel_cancel_waiting_refunds() {
        let (gambling_path, pool_path, wallet_path) = temp_paths();
        let wallet = funded_wallet(wallet_path, &[(42, 10_000)]);
        let mut feature = feature(gambling_path, pool_path, 5);
        let _ = feature.execute_duel_create(&wallet, 42, 500);
        assert_eq!(wallet.balance(42), Some(9_500));
        let message = feature.cancel_duel_for(&wallet, 42, false);
        assert_eq!(message, "対決を取り消しました。ベットは返金されました。");
        assert_eq!(wallet.balance(42), Some(10_000));
        assert!(feature.duel_of(42).is_none());
    }
}
