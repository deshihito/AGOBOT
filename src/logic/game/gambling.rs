//! ギャンブル系（スロット slot7／ダブルアップ／ブラックジャック／
//! BJ対決／ダイスベット）の内部状態・セッション・抽選と判定。
//! 元: core/game/gambling/gambling.py
//!
//! 設計（Python版のまま）:
//! - slot7 は 7 リール・1回 SLOT_BET 固定。内部状態として確変
//!   ``kakuhen``（残り回数）、6 の出現カウンタ ``six_counter``、
//!   連敗／連勝をユーザー単位で保持する
//! - double は内部モード ``internal_mode``（NORMAL / HELL / CHARGE /
//!   FEVER）で勝率が変わる（FEVER 0.75、他 0.60）。内部状態は
//!   slot7 と共有
//! - blackjack は対 NPC 戦、bj_duel は 1 対 1 の対決
//! - dice は数字当てベット（賞金は bet × max、支払いは呼び出し側）
//!
//! ここが持つのは定数・内部状態・セッション・抽選と判定まで。
//! コインの実移動（wallet の CAS）と JSON 保存（GamblingStore の
//! ファイル IO・DirtyFlush）は対象外で、保存形式の正規化
//! （``clean_state`` 等）だけを型として再現する。
//! 表示用の純関数として cog.py の ``_fmt_multiplier`` /
//! ``_double_payable``（バンクロール残高を引数化）も併せて移植する。

use rand::Rng;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// 経済定数（Python版 gambling.py のまま）
// ---------------------------------------------------------------------------

// --- slot7 ---
/// 1スピンあたりのベット（AGO）。
pub const SLOT_BET: i64 = 1000;
/// 1セッションで指定できるスピン回数の範囲。
pub const SLOT_MIN_SPINS: i64 = 10;
pub const SLOT_MAX_SPINS: i64 = 1000;
/// 天井: スピン開始時点で連敗がこれ以上なら基本倍率でなく天井報酬を出す。
pub const SLOT_PITY_STREAK: i64 = 3;
/// 天井報酬の倍率。
pub const SLOT_PITY_MULTIPLIER: i64 = 50;
/// 最多数字が7のときの倍率。
pub const SLOT_SEVEN_BONUS: i64 = 5;
/// 7が3つ以上揃うと確変に突入し、この回数が付与される。
pub const SLOT_KAKUHEN_SPINS: i64 = 7;
/// 確変中の報酬倍率。
pub const SLOT_KAKUHEN_MULTIPLIER: i64 = 3;
/// 確変中に7が7つ揃うと超JACKPOT（倍率・天井より優先）。
pub const SLOT_SUPER_JACKPOT_MULTIPLIER: i64 = 100000;
/// 確変外で6が揃った（5つ未満）ときのペナルティ倍率。
pub const SLOT_SIX_PENALTY_MULTIPLIER: i64 = 9;
/// リールの重み。数字6は通常／確変中で切り替わり、数字7は専用、他は OTHER。
pub const SLOT_WEIGHT_SIX_NORMAL: i64 = 16;
pub const SLOT_WEIGHT_SIX_KAKUHEN: i64 = 14;
pub const SLOT_WEIGHT_SEVEN: i64 = 5;
pub const SLOT_WEIGHT_OTHER: i64 = 8;
/// 確変外スピンで six_counter × この確率を引くとカウンタがリセットされ、
/// FORCE_SIX_PROBABILITY の確率で「先頭5リールが6」になる。
pub const SIX_COUNTER_RATE: f64 = 0.01;
pub const FORCE_SIX_PROBABILITY: f64 = 0.5;

/// 揃った個数 → 基本倍率。報酬は int(SLOT_BET × 倍率)。
/// Python版 SLOT_BASE_MULTIPLIERS（2 のみ float、他は int）を f64 に統一。
pub fn slot_base_multiplier(max_match: usize) -> Option<f64> {
    match max_match {
        2 => Some(1.1),
        3 => Some(6.0),
        4 => Some(25.0),
        5 => Some(120.0),
        6 => Some(500.0),
        7 => Some(2000.0),
        _ => None,
    }
}

// --- double ---
/// ダブルアップの最低ベット（AGO）。
pub const DOUBLE_MIN_BET: i64 = 1;
/// GO 成功ごとの倍率の伸び。
pub const DOUBLE_MULTIPLIER_STEP: f64 = 1.6;
/// 勝率。FEVER のときだけ上がる。
pub const DOUBLE_RATE_NORMAL: f64 = 0.60;
pub const DOUBLE_RATE_FEVER: f64 = 0.75;
/// internal_mode の遷移閾値。連敗3で HELL、6で CHARGE。
pub const DOUBLE_HELL_LOSE_STREAK: i64 = 3;
pub const DOUBLE_CHARGE_LOSE_STREAK: i64 = 6;
/// FEVER 中に連勝がこれに達すると NORMAL に戻る。
pub const DOUBLE_FEVER_EXIT_WIN_STREAK: i64 = 3;
/// キャッシュアウト額がこれを超えると HELL に落とされる。
pub const DOUBLE_HELL_PAYOUT_THRESHOLD: i64 = 500;

// --- blackjack ---
/// ブラックジャックの最低ベット（AGO）。
pub const BLACKJACK_MIN_BET: i64 = 10;
/// 山札の値（1〜9 と 10×4 の13枚から一様抽選）。
pub const CARD_VALUES: [i64; 13] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 10];
/// ディーラーがヒットを続ける上限（合計17未満で引く）。
pub const DEALER_STAND_TOTAL: i64 = 17;

// --- bj_duel ---
/// ブラックジャック対決の最低ベット（AGO）。
pub const DUEL_MIN_BET: i64 = 500;
/// transaction_history の理由コード（勝者の受け取り）。
pub const DUEL_HISTORY_REASON: &str = "gamble_bj_duel";

// --- dice ---
/// ダイスの最低ベット（AGO）。
pub const DICE_MIN_BET: i64 = 10;
/// 当て幅 max の範囲。賞金は bet × max。
pub const DICE_MIN_MAX: i64 = 5;
pub const DICE_MAX_MAX: i64 = 10000;

pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const INTERNAL_MODES: [&str; 4] = ["NORMAL", "HELL", "CHARGE", "FEVER"];
pub const SESSION_KINDS: [&str; 3] = ["slot", "double", "blackjack"];

// ---------------------------------------------------------------------------
// 純関数
// ---------------------------------------------------------------------------

/// 手札の合計（原典 calc_total: 21超なら11を1に読み替える）。
pub fn calc_total(hand: &[i64]) -> i64 {
    let mut cards = hand.to_vec();
    let mut total: i64 = cards.iter().sum();
    while total > 21 {
        match cards.iter().position(|&c| c == 11) {
            Some(idx) => {
                cards[idx] = 1;
                total = cards.iter().sum();
            }
            None => break,
        }
    }
    total
}

/// 数字0〜9のリール重み（原典 _reel_weights）。
///
/// six_suppressed（お祓い棒）が真なら「6」の重みを倍率で下げる（最小1）。
pub fn reel_weights(kakuhen: bool, six_suppressed: bool, six_multiplier: f64) -> [i64; 10] {
    let mut six = if kakuhen {
        SLOT_WEIGHT_SIX_KAKUHEN
    } else {
        SLOT_WEIGHT_SIX_NORMAL
    };
    if six_suppressed {
        six = (six as f64 * six_multiplier) as i64;
        if six < 1 {
            six = 1;
        }
    }
    let mut weights = [SLOT_WEIGHT_OTHER; 10];
    weights[6] = six;
    weights[7] = SLOT_WEIGHT_SEVEN;
    weights
}

/// 倍率の表示（cog.py の _fmt_multiplier）。
/// 2桁丸めだと 1.6^3=4.096 が「4.10」になり実際の配当と食い違うため、
/// 意味のある桁までそのまま出す（最低2桁は残す）。
pub fn fmt_multiplier(value: f64) -> String {
    let raw = format!("{value:.6}");
    let trimmed = raw.trim_end_matches('0');
    if let Some(frac) = trimmed.strip_suffix('.') {
        format!("{frac}.00")
    } else {
        let frac_len = trimmed.rsplit('.').next().map_or(0, |f| f.len());
        if frac_len == 1 {
            format!("{trimmed}0")
        } else {
            trimmed.to_string()
        }
    }
}

/// (倍率どおりの額, 今キャッシュアウトして実際に受け取れる額)
/// （cog.py の _double_payable）。
///
/// 配当の利益分はバンクロールから賄うため、バンクロールが不足すると
/// 実受取額は倍率どおりより少なくなる。`bankroll` はプール＋国庫の
/// 残高で、取得に失敗した場合は Python版の例外時フォールバックと
/// 同様に None を渡すと倍率どおりの額が返る。
pub fn double_payable(bet: i64, multiplier: f64, bankroll: Option<i64>) -> (i64, i64) {
    let nominal = (bet as f64 * multiplier) as i64;
    let profit = nominal - bet;
    if profit <= 0 {
        return (nominal, nominal);
    }
    match bankroll {
        None => (nominal, nominal),
        Some(available) => (nominal, bet + profit.min(available.max(0))),
    }
}

// ---------------------------------------------------------------------------
// 保存形式の正規化（_clean_* 系）。入力は最小限の JSON 値で受ける。
// ---------------------------------------------------------------------------

/// 最小限の JSON 値。Python の int / float 型区別（isinstance 判定）を
/// 再現するため Int と Float を分けて持つ。
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Python の isinstance(x, int)。bool は int のサブクラスなので
    /// True→1 / False→0 として受理する（原典 _clean_* の挙動どおり）。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            Json::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }

    /// Python の isinstance(x, (int, float)) を float(x) した値。
    pub fn as_float(&self) -> Option<f64> {
        match self {
            Json::Int(n) => Some(*n as f64),
            Json::Float(n) => Some(*n),
            Json::Bool(b) => Some(*b as i64 as f64),
            _ => None,
        }
    }

    /// Python の真値判定。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Float(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(a) => !a.is_empty(),
            Json::Obj(o) => !o.is_empty(),
        }
    }

    /// Python の str(x)。
    pub fn py_str(&self) -> String {
        match self {
            Json::Str(s) => s.clone(),
            Json::Bool(b) => {
                if *b {
                    "True".to_string()
                } else {
                    "False".to_string()
                }
            }
            Json::Int(n) => n.to_string(),
            Json::Float(n) => {
                if n.fract() == 0.0 && n.abs() < 1e16 {
                    format!("{n:.1}")
                } else {
                    format!("{n}")
                }
            }
            Json::Null => "None".to_string(),
            Json::Arr(_) | Json::Obj(_) => String::new(),
        }
    }
}

/// double の内部モード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InternalMode {
    #[default]
    Normal,
    Hell,
    Charge,
    Fever,
}

impl InternalMode {
    pub fn as_str(self) -> &'static str {
        match self {
            InternalMode::Normal => "NORMAL",
            InternalMode::Hell => "HELL",
            InternalMode::Charge => "CHARGE",
            InternalMode::Fever => "FEVER",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "NORMAL" => Some(InternalMode::Normal),
            "HELL" => Some(InternalMode::Hell),
            "CHARGE" => Some(InternalMode::Charge),
            "FEVER" => Some(InternalMode::Fever),
            _ => None,
        }
    }
}

/// ユーザー単位の内部状態（slot7 と double で共有）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserState {
    pub kakuhen: i64,
    pub six_counter: i64,
    pub lose_streak: i64,
    pub win_streak: i64,
    pub internal_mode: InternalMode,
}

/// 原典 _clean_user: 正の int のみ残し、モードは既知のものだけ通す。
pub fn clean_user(raw: Option<&Json>) -> UserState {
    let mut user = UserState::default();
    let Some(raw) = raw else { return user };
    if !matches!(raw, Json::Obj(_)) {
        return user;
    }
    for (key, slot) in [
        ("kakuhen", &mut user.kakuhen),
        ("six_counter", &mut user.six_counter),
        ("lose_streak", &mut user.lose_streak),
        ("win_streak", &mut user.win_streak),
    ] {
        if let Some(value) = raw.get(key).and_then(Json::as_int) {
            if value > 0 {
                *slot = value;
            }
        }
    }
    if let Some(Json::Str(mode)) = raw.get("internal_mode") {
        if let Some(mode) = InternalMode::from_name(mode) {
            user.internal_mode = mode;
        }
    }
    user
}

/// 進行中セッション（ユーザーごとに1つまで）。
#[derive(Debug, Clone, PartialEq)]
pub enum Session {
    Slot {
        remaining: i64,
        total: i64,
    },
    Double {
        bet: i64,
        multiplier: f64,
        streak: i64,
    },
    Blackjack {
        bet: i64,
        player: Vec<i64>,
        dealer: Vec<i64>,
    },
}

impl Session {
    pub fn kind(&self) -> &'static str {
        match self {
            Session::Slot { .. } => "slot",
            Session::Double { .. } => "double",
            Session::Blackjack { .. } => "blackjack",
        }
    }
}

fn clean_card_list(raw: Option<&Json>) -> Option<Vec<i64>> {
    let Json::Arr(items) = raw? else { return None };
    let mut cards = Vec::with_capacity(items.len());
    for item in items {
        cards.push(item.as_int()?);
    }
    Some(cards)
}

/// 原典 _clean_session: 形式が壊れたセッションは None（破棄）。
pub fn clean_session(raw: Option<&Json>) -> Option<Session> {
    let raw = raw?;
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    match raw.get("kind") {
        Some(Json::Str(kind)) if kind == "slot" => {
            let remaining = raw.get("remaining").and_then(Json::as_int)?;
            let total = raw.get("total").and_then(Json::as_int)?;
            if remaining > 0 {
                Some(Session::Slot { remaining, total })
            } else {
                None
            }
        }
        Some(Json::Str(kind)) if kind == "double" => {
            let bet = raw.get("bet").and_then(Json::as_int)?;
            let multiplier = raw.get("multiplier").and_then(Json::as_float)?;
            let streak = raw.get("streak").and_then(Json::as_int)?;
            if bet > 0 && multiplier >= 1.0 && streak >= 0 {
                Some(Session::Double {
                    bet,
                    multiplier,
                    streak,
                })
            } else {
                None
            }
        }
        Some(Json::Str(kind)) if kind == "blackjack" => {
            let bet = raw.get("bet").and_then(Json::as_int)?;
            let player = clean_card_list(raw.get("player"))?;
            let dealer = clean_card_list(raw.get("dealer"))?;
            if bet > 0 && player.len() >= 2 && dealer.len() >= 2 {
                Some(Session::Blackjack {
                    bet,
                    player,
                    dealer,
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

/// BJ対決の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuelState {
    Waiting,
    Playing,
}

impl DuelState {
    pub fn as_str(self) -> &'static str {
        match self {
            DuelState::Waiting => "waiting",
            DuelState::Playing => "playing",
        }
    }
}

/// BJ対決（個人セッションとは別枠）。手札は参加順（作成者→挑戦者）を保持する。
#[derive(Debug, Clone, PartialEq)]
pub struct Duel {
    pub bet: i64,
    pub creator: String,
    pub challenger: Option<String>,
    pub hands: Vec<(String, Vec<i64>)>,
    pub stood: Vec<String>,
    pub state: DuelState,
    pub created_at: f64,
}

impl Duel {
    pub fn hand(&self, user_id: &str) -> Option<&Vec<i64>> {
        self.hands
            .iter()
            .find(|(uid, _)| uid == user_id)
            .map(|(_, h)| h)
    }

    pub fn hand_mut(&mut self, user_id: &str) -> Option<&mut Vec<i64>> {
        self.hands
            .iter_mut()
            .find(|(uid, _)| uid == user_id)
            .map(|(_, h)| h)
    }

    /// 参加者ごとの手札合計（原典 _duel_snapshot の totals）。
    pub fn totals(&self) -> Vec<(String, i64)> {
        self.hands
            .iter()
            .map(|(uid, hand)| (uid.clone(), calc_total(hand)))
            .collect()
    }

    /// 表示用スナップショット（原典 _duel_snapshot）。
    pub fn snapshot(&self, key: &str) -> DuelSnapshot {
        DuelSnapshot {
            id: key.to_string(),
            bet: self.bet,
            creator: self.creator.clone(),
            challenger: self.challenger.clone(),
            hands: self.hands.clone(),
            stood: self.stood.clone(),
            state: self.state,
            created_at: self.created_at,
            totals: self.totals(),
        }
    }
}

/// 原典 _clean_duel: 形式が壊れた対決は None（破棄）。
/// state は保存値でなく challenger の有無から導出される（原典どおり）。
pub fn clean_duel(raw: Option<&Json>) -> Option<Duel> {
    let raw = raw?;
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    let bet = raw.get("bet").and_then(Json::as_int)?;
    let creator_raw = raw.get("creator")?;
    if bet <= 0 || !creator_raw.truthy() {
        return None;
    }
    let creator = creator_raw.py_str();
    let challenger = match raw.get("challenger") {
        Some(value) if value.truthy() => Some(value.py_str()),
        _ => None,
    };
    let mut hands: Vec<(String, Vec<i64>)> = Vec::new();
    if let Some(Json::Obj(entries)) = raw.get("hands") {
        for (uid, cards) in entries {
            if let Some(cards) = clean_card_list(Some(cards)) {
                hands.push((uid.clone(), cards));
            }
        }
    }
    let mut stood: Vec<String> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("stood") {
        for item in items {
            stood.push(item.py_str());
        }
    }
    let created_at = raw
        .get("created_at")
        .and_then(Json::as_float)
        .unwrap_or(0.0);
    Some(Duel {
        bet,
        creator,
        challenger: challenger.clone(),
        hands,
        stood,
        state: if challenger.is_some() {
            DuelState::Playing
        } else {
            DuelState::Waiting
        },
        created_at,
    })
}

/// ストア全体の状態（保存形式）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamblingState {
    pub users: HashMap<String, UserState>,
    pub sessions: HashMap<String, Session>,
    pub duels: HashMap<String, Duel>,
}

/// 原典 _clean_state。
pub fn clean_state(raw: Option<&Json>) -> GamblingState {
    let mut state = GamblingState::default();
    let Some(raw) = raw else { return state };
    if !matches!(raw, Json::Obj(_)) {
        return state;
    }
    if let Some(Json::Obj(users)) = raw.get("users") {
        for (uid, entry) in users {
            state.users.insert(uid.clone(), clean_user(Some(entry)));
        }
    }
    if let Some(Json::Obj(sessions)) = raw.get("sessions") {
        for (uid, entry) in sessions {
            if let Some(session) = clean_session(Some(entry)) {
                state.sessions.insert(uid.clone(), session);
            }
        }
    }
    if let Some(Json::Obj(duels)) = raw.get("duels") {
        for (key, entry) in duels {
            if let Some(duel) = clean_duel(Some(entry)) {
                state.duels.insert(key.clone(), duel);
            }
        }
    }
    state
}

// ---------------------------------------------------------------------------
// 結果型
// ---------------------------------------------------------------------------

/// 未完了セッション／対決の返金対象（原典 orphaned_refunds の要素）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refund {
    pub user_id: String,
    pub kind: &'static str,
    pub amount: i64,
}

/// 1スピンの結果（原典 spin_slot の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct SpinResult {
    pub reels: Vec<i64>,
    pub max_match: usize,
    pub matched_number: i64,
    /// このスピンで確定したコイン増減（負数あり）。
    pub reward: i64,
    /// 真のときは 66666 イベントで、呼び出し側が残高を全額没収する。
    pub confiscate: bool,
    pub events: Vec<&'static str>,
    pub kakuhen: i64,
    pub remaining: i64,
    pub total: i64,
    pub finished: bool,
}

/// ダブルアップ GO の結果（原典 double_go の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct DoubleGoResult {
    pub win: bool,
    pub bet: i64,
    pub multiplier: f64,
    pub streak: i64,
    pub current_value: i64,
    pub finished: bool,
}

/// ダブルアップ キャッシュアウトの結果（原典 double_cashout の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct DoubleCashoutResult {
    pub bet: i64,
    pub payout: i64,
    pub multiplier: f64,
    pub streak: i64,
}

/// ブラックジャック ヒットの結果（原典 blackjack_hit の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct BlackjackHitResult {
    pub player: Vec<i64>,
    pub dealer_first: i64,
    pub total: i64,
    pub bust: bool,
    pub bet: i64,
    pub payout: i64,
}

/// ブラックジャックの勝敗（原典 outcome 文字列）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BjOutcome {
    Win,
    Lose,
    Push,
}

impl BjOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            BjOutcome::Win => "win",
            BjOutcome::Lose => "lose",
            BjOutcome::Push => "push",
        }
    }
}

/// ブラックジャック スタンドの結果（原典 blackjack_stand の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct BlackjackStandResult {
    pub player: Vec<i64>,
    pub dealer: Vec<i64>,
    pub player_total: i64,
    pub dealer_total: i64,
    pub outcome: BjOutcome,
    pub bet: i64,
    pub payout: i64,
}

/// 対決の表示用スナップショット（原典 _duel_snapshot）。
#[derive(Debug, Clone, PartialEq)]
pub struct DuelSnapshot {
    pub id: String,
    pub bet: i64,
    pub creator: String,
    pub challenger: Option<String>,
    pub hands: Vec<(String, Vec<i64>)>,
    pub stood: Vec<String>,
    pub state: DuelState,
    pub created_at: f64,
    pub totals: Vec<(String, i64)>,
}

/// 対決の決着（原典 _finish_duel の result）。
#[derive(Debug, Clone, PartialEq)]
pub struct DuelFinish {
    pub winner: Option<String>,
    pub draw: bool,
    pub bet: i64,
    pub creator: String,
    pub challenger: Option<String>,
    pub hands: Vec<(String, Vec<i64>)>,
    pub totals: Vec<(String, i64)>,
    /// バーストで決着した場合のバーストしたユーザー。
    pub bust: Option<String>,
    /// 中断（cancel_duel）で決着した場合の中断者。
    pub forfeited_by: Option<String>,
}

/// 対決のヒット／スタンドの結果。原典は決着時は finish dict、
/// 継続時は snapshot + finished=false を返す。
#[derive(Debug, Clone, PartialEq)]
pub enum DuelAction {
    Ongoing(DuelSnapshot),
    Finished(DuelFinish),
}

/// 対決の取り消し／中断の結果（原典 cancel_duel の返り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct DuelCancel {
    /// 取り消し時点の状態（"waiting" / "playing"）。
    pub state: DuelState,
    pub refunds: Vec<Refund>,
    pub forfeited_by: Option<String>,
    /// 対戦中の中断時のみ入る決着情報。
    pub result: Option<DuelFinish>,
}

/// ダイスベットの結果（原典 play_dice の返り値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceResult {
    pub rolled: i64,
    pub hit: bool,
}

// ---------------------------------------------------------------------------
// ストア（状態遷移と抽選・判定。保存 IO は持たない）
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct GamblingStore {
    users: HashMap<String, UserState>,
    sessions: HashMap<String, Session>,
    duels: HashMap<String, Duel>,
}

/// 重み付きで数字を1つ引く（Python版 random.choices の単一抽選相当）。
fn weighted_pick(rng: &mut impl Rng, weights: &[i64; 10]) -> i64 {
    let total: i64 = weights.iter().sum();
    let mut pick = rng.gen_range(0..total);
    for (digit, weight) in weights.iter().enumerate() {
        if pick < *weight {
            return digit as i64;
        }
        pick -= *weight;
    }
    9
}

impl GamblingStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_state(state: GamblingState) -> Self {
        Self {
            users: state.users,
            sessions: state.sessions,
            duels: state.duels,
        }
    }

    pub fn state(&self) -> GamblingState {
        GamblingState {
            users: self.users.clone(),
            sessions: self.sessions.clone(),
            duels: self.duels.clone(),
        }
    }

    fn user_locked(&mut self, user_id: &str) -> &mut UserState {
        self.users.entry(user_id.to_string()).or_default()
    }

    /// 内部状態の表示用コピー（原典 user_state）。
    pub fn user_state(&mut self, user_id: &str) -> UserState {
        *self.user_locked(user_id)
    }

    pub fn session(&self, user_id: &str) -> Option<Session> {
        self.sessions.get(user_id).cloned()
    }

    /// double の勝率（原典 internal_rate: FEVER のときだけ 0.75）。
    pub fn internal_rate(&mut self, user_id: &str) -> f64 {
        match self.user_locked(user_id).internal_mode {
            InternalMode::Fever => DOUBLE_RATE_FEVER,
            _ => DOUBLE_RATE_NORMAL,
        }
    }

    /// 未完了セッションの返金対象を取り出す（取り出した分は消える）。
    ///
    /// slot は未消化スピン分（remaining × SLOT_BET）、double /
    /// blackjack はベット全額。bj_duel は募集中は作成者へ、
    /// 対戦中は双方へ全額返金。
    pub fn orphaned_refunds(&mut self) -> Vec<Refund> {
        let mut refunds = Vec::new();
        let sessions = std::mem::take(&mut self.sessions);
        for (uid, session) in sessions {
            let (kind, amount) = match &session {
                Session::Slot { remaining, .. } => ("slot", remaining * SLOT_BET),
                Session::Double { bet, .. } => ("double", *bet),
                Session::Blackjack { bet, .. } => ("blackjack", *bet),
            };
            if amount > 0 {
                refunds.push(Refund {
                    user_id: uid,
                    kind,
                    amount,
                });
            }
        }
        let duels = std::mem::take(&mut self.duels);
        for (_, duel) in duels {
            refunds.push(Refund {
                user_id: duel.creator.clone(),
                kind: "bj_duel",
                amount: duel.bet,
            });
            if let Some(challenger) = &duel.challenger {
                refunds.push(Refund {
                    user_id: challenger.clone(),
                    kind: "bj_duel",
                    amount: duel.bet,
                });
            }
        }
        refunds
    }

    // -------------------------------------------------------------- slot7
    /// スロットセッションを開始する（ベットは呼び出し側が支払い済み）。
    pub fn start_slot(&mut self, user_id: &str, spins: i64) -> Result<Session, String> {
        if !(SLOT_MIN_SPINS..=SLOT_MAX_SPINS).contains(&spins) {
            return Err(format!(
                "回数は{SLOT_MIN_SPINS}〜{SLOT_MAX_SPINS}回で指定してください。"
            ));
        }
        if self.sessions.contains_key(user_id) {
            return Err("進行中のゲームがあります。先にそちらを終えてください。".to_string());
        }
        let session = Session::Slot {
            remaining: spins,
            total: spins,
        };
        self.sessions.insert(user_id.to_string(), session.clone());
        Ok(session)
    }

    /// リールを7つ引く。force_six のとき先頭5リールが6で固定される。
    fn draw_reels(rng: &mut impl Rng, weights: &[i64; 10], force_six: bool) -> Vec<i64> {
        if force_six {
            let mut reels = vec![6; 5];
            for _ in 0..2 {
                reels.push(rng.gen_range(0..10));
            }
            reels
        } else {
            (0..7).map(|_| weighted_pick(rng, weights)).collect()
        }
    }

    /// 1スピン回して結果を返す。原典 Slot7View.spin の状態遷移を再現する。
    ///
    /// `six_suppressed` はお祓い棒の効果で、呼び出し側が items の
    /// 効果状態を引いて渡す。
    pub fn spin_slot(
        &mut self,
        rng: &mut impl Rng,
        user_id: &str,
        six_suppressed: bool,
        six_multiplier: f64,
    ) -> Result<SpinResult, String> {
        let (total_spins, remaining_now) = match self.sessions.get(user_id) {
            Some(Session::Slot { remaining, total }) => (*total, *remaining),
            _ => return Err("スロットのセッションがありません。".to_string()),
        };
        let st = self.user_locked(user_id);
        let kakuhen_active = st.kakuhen > 0;
        if kakuhen_active {
            st.six_counter += 1;
        }
        let mut force_six = false;
        if !kakuhen_active {
            let counter = st.six_counter;
            if rng.gen::<f64>() < counter as f64 * SIX_COUNTER_RATE {
                st.six_counter = 0;
                force_six = rng.gen::<f64>() < FORCE_SIX_PROBABILITY;
            }
        }
        let weights = reel_weights(kakuhen_active, six_suppressed, six_multiplier);
        let reels = Self::draw_reels(rng, &weights, force_six);
        let st = self.user_locked(user_id);
        let settled = settle_spin(st, &reels, kakuhen_active);
        let remaining = remaining_now - 1;
        let finished = remaining <= 0;
        if finished {
            self.sessions.remove(user_id);
        } else if let Some(Session::Slot { remaining: r, .. }) = self.sessions.get_mut(user_id) {
            *r = remaining;
        }
        Ok(SpinResult {
            reels,
            max_match: settled.max_match,
            matched_number: settled.matched_number,
            reward: settled.reward,
            confiscate: settled.confiscate,
            events: settled.events,
            kakuhen: settled.kakuhen,
            remaining: if finished { 0 } else { remaining },
            total: total_spins,
            finished,
        })
    }

    // -------------------------------------------------------------- double
    /// ダブルアップを開始する（ベットは呼び出し側が支払い済み）。
    pub fn start_double(&mut self, user_id: &str, bet: i64) -> Result<Session, String> {
        if bet < DOUBLE_MIN_BET {
            return Err(format!(
                "ベットは{DOUBLE_MIN_BET} AGO以上で指定してください。"
            ));
        }
        if self.sessions.contains_key(user_id) {
            return Err("進行中のゲームがあります。先にそちらを終えてください。".to_string());
        }
        let session = Session::Double {
            bet,
            multiplier: 1.0,
            streak: 0,
        };
        self.sessions.insert(user_id.to_string(), session.clone());
        Ok(session)
    }

    /// GO を1回引く。原典 DoubleView.go_button の状態遷移を再現する。
    pub fn double_go(
        &mut self,
        rng: &mut impl Rng,
        user_id: &str,
    ) -> Result<DoubleGoResult, String> {
        let (bet, mut multiplier, mut streak) = match self.sessions.get(user_id) {
            Some(Session::Double {
                bet,
                multiplier,
                streak,
            }) => (*bet, *multiplier, *streak),
            _ => return Err("ダブルアップのセッションがありません。".to_string()),
        };
        let st = self.user_locked(user_id);
        let rate = match st.internal_mode {
            InternalMode::Fever => DOUBLE_RATE_FEVER,
            _ => DOUBLE_RATE_NORMAL,
        };
        let win = rng.gen::<f64>() < rate;
        let finished;
        if win {
            streak += 1;
            multiplier *= DOUBLE_MULTIPLIER_STEP;
            st.win_streak += 1;
            st.lose_streak = 0;
            if st.internal_mode == InternalMode::Charge {
                st.internal_mode = InternalMode::Fever;
            }
            if st.internal_mode == InternalMode::Fever
                && st.win_streak >= DOUBLE_FEVER_EXIT_WIN_STREAK
            {
                st.internal_mode = InternalMode::Normal;
                st.win_streak = 0;
            }
            finished = false;
            if let Some(Session::Double {
                multiplier: m,
                streak: s,
                ..
            }) = self.sessions.get_mut(user_id)
            {
                *m = multiplier;
                *s = streak;
            }
        } else {
            st.lose_streak += 1;
            st.win_streak = 0;
            if st.lose_streak >= DOUBLE_CHARGE_LOSE_STREAK {
                st.internal_mode = InternalMode::Charge;
            } else if st.lose_streak >= DOUBLE_HELL_LOSE_STREAK {
                st.internal_mode = InternalMode::Hell;
            }
            self.sessions.remove(user_id);
            finished = true;
        }
        Ok(DoubleGoResult {
            win,
            bet,
            multiplier,
            streak,
            current_value: (bet as f64 * multiplier) as i64,
            finished,
        })
    }

    /// 現在の倍率で確定する。原典 DoubleView.cashout_button を再現する。
    pub fn double_cashout(&mut self, user_id: &str) -> Result<DoubleCashoutResult, String> {
        let (bet, multiplier, streak) = match self.sessions.get(user_id) {
            Some(Session::Double {
                bet,
                multiplier,
                streak,
            }) => (*bet, *multiplier, *streak),
            _ => return Err("ダブルアップのセッションがありません。".to_string()),
        };
        let payout = (bet as f64 * multiplier) as i64;
        if payout > DOUBLE_HELL_PAYOUT_THRESHOLD {
            self.user_locked(user_id).internal_mode = InternalMode::Hell;
        }
        self.sessions.remove(user_id);
        Ok(DoubleCashoutResult {
            bet,
            payout,
            multiplier,
            streak,
        })
    }

    // -------------------------------------------------------------- blackjack
    fn draw_card(rng: &mut impl Rng) -> i64 {
        CARD_VALUES[rng.gen_range(0..CARD_VALUES.len())]
    }

    /// ブラックジャックを開始する（ベットは呼び出し側が支払い済み）。
    pub fn start_blackjack(
        &mut self,
        rng: &mut impl Rng,
        user_id: &str,
        bet: i64,
    ) -> Result<Session, String> {
        if bet < BLACKJACK_MIN_BET {
            return Err(format!(
                "ベットは{BLACKJACK_MIN_BET} AGO以上で指定してください。"
            ));
        }
        if self.sessions.contains_key(user_id) {
            return Err("進行中のゲームがあります。先にそちらを終えてください。".to_string());
        }
        let session = Session::Blackjack {
            bet,
            player: vec![Self::draw_card(rng), Self::draw_card(rng)],
            dealer: vec![Self::draw_card(rng), Self::draw_card(rng)],
        };
        self.sessions.insert(user_id.to_string(), session.clone());
        Ok(session)
    }

    /// ヒット。バーストしたらセッション終了（配当0）。
    pub fn blackjack_hit(
        &mut self,
        rng: &mut impl Rng,
        user_id: &str,
    ) -> Result<BlackjackHitResult, String> {
        match self.sessions.get(user_id) {
            Some(Session::Blackjack { .. }) => {}
            _ => return Err("ブラックジャックのセッションがありません。".to_string()),
        }
        let card = Self::draw_card(rng);
        let (bet, player, dealer_first) = match self.sessions.get_mut(user_id) {
            Some(Session::Blackjack {
                bet,
                player,
                dealer,
            }) => {
                player.push(card);
                (*bet, player.clone(), dealer[0])
            }
            _ => unreachable!(),
        };
        let total = calc_total(&player);
        let bust = total > 21;
        if bust {
            self.sessions.remove(user_id);
        }
        Ok(BlackjackHitResult {
            dealer_first,
            player,
            total,
            bust,
            bet,
            payout: 0,
        })
    }

    /// スタンド。ディーラーは17未満で引き続け、原典の配当で決着する。
    pub fn blackjack_stand(
        &mut self,
        rng: &mut impl Rng,
        user_id: &str,
    ) -> Result<BlackjackStandResult, String> {
        let (bet, player, mut dealer) = match self.sessions.get(user_id) {
            Some(Session::Blackjack {
                bet,
                player,
                dealer,
            }) => (*bet, player.clone(), dealer.clone()),
            _ => return Err("ブラックジャックのセッションがありません。".to_string()),
        };
        while calc_total(&dealer) < DEALER_STAND_TOTAL {
            dealer.push(Self::draw_card(rng));
        }
        let player_total = calc_total(&player);
        let dealer_total = calc_total(&dealer);
        let (outcome, payout) = if dealer_total > 21 || player_total > dealer_total {
            (BjOutcome::Win, bet * 2)
        } else if player_total < dealer_total {
            (BjOutcome::Lose, 0)
        } else {
            (BjOutcome::Push, bet)
        };
        self.sessions.remove(user_id);
        Ok(BlackjackStandResult {
            player,
            dealer,
            player_total,
            dealer_total,
            outcome,
            bet,
            payout,
        })
    }

    // -------------------------------------------------------------- bj_duel
    fn duel_key_of(&self, user_id: &str) -> Option<String> {
        self.duels
            .iter()
            .find(|(_, duel)| {
                duel.creator == user_id || duel.challenger.as_deref() == Some(user_id)
            })
            .map(|(key, _)| key.clone())
    }

    /// ユーザーが参加している対決（募集中の作成分を含む）を返す。
    pub fn duel_of(&self, user_id: &str) -> Option<DuelSnapshot> {
        let key = self.duel_key_of(user_id)?;
        self.duels.get(&key).map(|duel| duel.snapshot(&key))
    }

    /// 参加者を募集中の対決一覧。
    pub fn open_duels(&self) -> Vec<DuelSnapshot> {
        self.duels
            .iter()
            .filter(|(_, duel)| duel.state == DuelState::Waiting)
            .map(|(key, duel)| duel.snapshot(key))
            .collect()
    }

    /// 対決を作成する（ベットは呼び出し側がエスクロー済み）。
    /// `now` は作成時刻（Unix秒、原典 time.time()）。
    pub fn create_duel(
        &mut self,
        user_id: &str,
        bet: i64,
        now: f64,
    ) -> Result<DuelSnapshot, String> {
        if bet < DUEL_MIN_BET {
            return Err(format!(
                "ベットは{DUEL_MIN_BET} AGO以上で指定してください。"
            ));
        }
        if self.duel_of(user_id).is_some() {
            return Err("すでに参加中の対決があります。".to_string());
        }
        let duel = Duel {
            bet,
            creator: user_id.to_string(),
            challenger: None,
            hands: Vec::new(),
            stood: Vec::new(),
            state: DuelState::Waiting,
            created_at: now,
        };
        self.duels.insert(user_id.to_string(), duel);
        Ok(self.duels[user_id].snapshot(user_id))
    }

    /// 対決に参加する（ベットは呼び出し側がエスクロー済み）。
    /// 参加が確定した時点で両者へ2枚ずつ配る。
    pub fn join_duel(
        &mut self,
        rng: &mut impl Rng,
        creator_id: &str,
        challenger_id: &str,
    ) -> Result<DuelSnapshot, String> {
        match self.duels.get(creator_id) {
            Some(duel) if duel.state == DuelState::Waiting => {}
            _ => return Err("その対決はもう始まっています。".to_string()),
        }
        if challenger_id == creator_id {
            return Err("自分の対決には参加できません。".to_string());
        }
        if self.duel_of(challenger_id).is_some() {
            return Err("すでに参加中の対決があります。".to_string());
        }
        let creator_hand = vec![Self::draw_card(rng), Self::draw_card(rng)];
        let challenger_hand = vec![Self::draw_card(rng), Self::draw_card(rng)];
        let duel = self.duels.get_mut(creator_id).expect("duel exists");
        duel.challenger = Some(challenger_id.to_string());
        duel.state = DuelState::Playing;
        duel.hands = vec![
            (creator_id.to_string(), creator_hand),
            (challenger_id.to_string(), challenger_hand),
        ];
        Ok(duel.snapshot(creator_id))
    }

    fn finish_duel(&mut self, key: &str, winner: Option<String>) -> DuelFinish {
        let duel = self.duels.remove(key).expect("duel exists");
        DuelFinish {
            draw: winner.is_none(),
            winner,
            bet: duel.bet,
            creator: duel.creator.clone(),
            challenger: duel.challenger.clone(),
            totals: duel.totals(),
            hands: duel.hands.clone(),
            bust: None,
            forfeited_by: None,
        }
    }

    fn duel_for_action(&self, user_id: &str) -> Result<(String, &Duel), String> {
        if let Some(key) = self.duel_key_of(user_id) {
            let duel = &self.duels[&key];
            if duel.state != DuelState::Playing {
                return Err("対決はまだ始まっていません。".to_string());
            }
            return Ok((key, duel));
        }
        Err("参加中の対決がありません。".to_string())
    }

    /// 両者がスタンドしていたら決着させる。
    fn settle_if_both_stood(&mut self, key: &str) -> Option<DuelFinish> {
        let duel = self.duels.get(key)?;
        let players = [Some(duel.creator.clone()), duel.challenger.clone()];
        if !players
            .iter()
            .flatten()
            .all(|p| duel.stood.iter().any(|s| s == p))
        {
            return None;
        }
        let totals = duel.totals();
        let total_of = |uid: &str| {
            totals
                .iter()
                .find(|(id, _)| id == uid)
                .map(|(_, t)| *t)
                .unwrap_or(0)
        };
        let creator_total = total_of(&duel.creator);
        let challenger_total = duel
            .challenger
            .as_deref()
            .map(total_of)
            .unwrap_or(creator_total);
        let winner = if creator_total == challenger_total {
            None
        } else if creator_total > challenger_total {
            Some(duel.creator.clone())
        } else {
            duel.challenger.clone()
        };
        Some(self.finish_duel(key, winner))
    }

    /// ヒット。バーストしたら相手の勝ちで即決着。21 は自動スタンド。
    pub fn duel_hit(&mut self, rng: &mut impl Rng, user_id: &str) -> Result<DuelAction, String> {
        let (key, _) = self.duel_for_action(user_id)?;
        if self.duels[&key].stood.iter().any(|s| s == user_id) {
            return Err("すでにスタンドしています。".to_string());
        }
        let card = Self::draw_card(rng);
        let total = {
            let duel = self.duels.get_mut(&key).expect("duel exists");
            let hand = duel.hand_mut(user_id).expect("participant has a hand");
            hand.push(card);
            calc_total(hand)
        };
        if total > 21 {
            let duel = &self.duels[&key];
            let opponent = if user_id == duel.creator {
                duel.challenger.clone()
            } else {
                Some(duel.creator.clone())
            };
            let mut result = self.finish_duel(&key, opponent);
            result.bust = Some(user_id.to_string());
            return Ok(DuelAction::Finished(result));
        }
        if total == 21 {
            let duel = self.duels.get_mut(&key).expect("duel exists");
            if !duel.stood.iter().any(|s| s == user_id) {
                duel.stood.push(user_id.to_string());
            }
        }
        if let Some(settled) = self.settle_if_both_stood(&key) {
            return Ok(DuelAction::Finished(settled));
        }
        Ok(DuelAction::Ongoing(self.duels[&key].snapshot(&key)))
    }

    /// スタンド。両者がスタンドしたら合計の大きい方の勝ち。
    pub fn duel_stand(&mut self, user_id: &str) -> Result<DuelAction, String> {
        let (key, _) = self.duel_for_action(user_id)?;
        {
            let duel = self.duels.get_mut(&key).expect("duel exists");
            if !duel.stood.iter().any(|s| s == user_id) {
                duel.stood.push(user_id.to_string());
            }
        }
        if let Some(settled) = self.settle_if_both_stood(&key) {
            return Ok(DuelAction::Finished(settled));
        }
        Ok(DuelAction::Ongoing(self.duels[&key].snapshot(&key)))
    }

    /// 対決を取り消し／中断する。
    ///
    /// 募集中（waiting）は作成者だけが取り消せ、ベットは全額返金
    /// （`refunds` に返金対象が入る）。対戦中（playing）の中断は
    /// 中断した側の敗北として即決着し、`refunds` は空で決着情報は
    /// `result` に入る。
    pub fn cancel_duel(&mut self, user_id: &str) -> Result<DuelCancel, String> {
        if let Some(key) = self.duel_key_of(user_id) {
            let duel = &self.duels[&key];
            if duel.state == DuelState::Waiting {
                if duel.creator != user_id {
                    return Err("取り消せるのは作成者だけです。".to_string());
                }
                let bet = duel.bet;
                let creator = duel.creator.clone();
                self.duels.remove(&key);
                return Ok(DuelCancel {
                    state: DuelState::Waiting,
                    refunds: vec![Refund {
                        user_id: creator,
                        kind: "bj_duel",
                        amount: bet,
                    }],
                    forfeited_by: None,
                    result: None,
                });
            }
            let opponent = if user_id == duel.creator {
                duel.challenger.clone()
            } else {
                Some(duel.creator.clone())
            };
            let mut result = self.finish_duel(&key, opponent);
            result.forfeited_by = Some(user_id.to_string());
            return Ok(DuelCancel {
                state: DuelState::Playing,
                refunds: Vec::new(),
                forfeited_by: Some(user_id.to_string()),
                result: Some(result),
            });
        }
        Err("参加中の対決がありません。".to_string())
    }

    // -------------------------------------------------------------- dice
    /// 数字当ての抽選（当たれば bet × max が賞金）。
    /// 状態は持たない。ベットの支払いと賞金の払いは呼び出し側が行う。
    pub fn play_dice(
        &self,
        rng: &mut impl Rng,
        max_value: i64,
        number: i64,
    ) -> Result<DiceResult, String> {
        if !(DICE_MIN_MAX..=DICE_MAX_MAX).contains(&max_value) {
            return Err(format!(
                "範囲は{DICE_MIN_MAX}〜{DICE_MAX_MAX}で指定してください。"
            ));
        }
        if !(1..=max_value).contains(&number) {
            return Err("予想は範囲内の数字で指定してください。".to_string());
        }
        let rolled = rng.gen_range(1..=max_value);
        Ok(DiceResult {
            rolled,
            hit: rolled == number,
        })
    }
}

// ---------------------------------------------------------------------------
// スピンの精算（リールが決まれば決定的な部分）
// ---------------------------------------------------------------------------

struct SettleOutcome {
    max_match: usize,
    matched_number: i64,
    reward: i64,
    confiscate: bool,
    events: Vec<&'static str>,
    kakuhen: i64,
}

/// 原典 spin_slot のうち、リール確定後の報酬計算と内部状態遷移。
/// six_counter の加算と force_six 判定は呼び出し側（spin_slot）が行う。
/// `kakuhen_active` はスピン開始時点で確変中だったかどうか。
fn settle_spin(st: &mut UserState, reels: &[i64], kakuhen_active: bool) -> SettleOutcome {
    let mut counts = [0usize; 10];
    for digit in reels {
        counts[*digit as usize] += 1;
    }
    let max_match = counts.iter().copied().max().unwrap_or(0);
    // 原典は max(counts, key=counts.get)。同数のタイブレークは
    // 最初に現れた数字を採る。
    let matched_number = reels
        .iter()
        .copied()
        .find(|d| counts[*d as usize] == max_match)
        .unwrap_or(0);
    let mut events: Vec<&'static str> = Vec::new();
    let mut reward: i64 = 0;
    let mut confiscate = false;
    if st.lose_streak >= SLOT_PITY_STREAK {
        reward = SLOT_BET * SLOT_PITY_MULTIPLIER;
        st.lose_streak = 0;
        events.push("pity");
    } else if max_match >= 2 {
        reward = (SLOT_BET as f64 * slot_base_multiplier(max_match).unwrap_or(0.0)) as i64;
        if matched_number == 7 {
            reward *= SLOT_SEVEN_BONUS;
            events.push("seven_bonus");
            if max_match >= 3 {
                st.kakuhen = SLOT_KAKUHEN_SPINS;
                events.push("kakuhen_start");
            }
        } else if matched_number == 6 && !kakuhen_active {
            if max_match >= 5 {
                confiscate = true;
                reward = 0;
                events.push("six_confiscate");
            } else {
                reward = -SLOT_BET * SLOT_SIX_PENALTY_MULTIPLIER;
                events.push("six_penalty");
            }
        }
        if kakuhen_active {
            if max_match >= 3 && matched_number == 6 {
                st.kakuhen -= 1;
                events.push("kakuhen_decrease");
            } else {
                reward *= SLOT_KAKUHEN_MULTIPLIER;
                events.push("kakuhen_multiplier");
            }
            if counts[7] >= 2 {
                st.kakuhen += 1;
                events.push("kakuhen_extend");
            }
            if reels == [7; 7] {
                reward = SLOT_BET * SLOT_SUPER_JACKPOT_MULTIPLIER;
                confiscate = false;
                events.push("super_jackpot");
            }
        }
        st.lose_streak = 0;
    } else {
        st.lose_streak += 1;
    }
    if kakuhen_active {
        st.kakuhen -= 1;
        if st.kakuhen <= 0 {
            st.kakuhen = 0;
            events.push("kakuhen_end");
        }
    }
    SettleOutcome {
        max_match,
        matched_number,
        reward,
        confiscate,
        events,
        kakuhen: st.kakuhen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng(seed: u64) -> StdRng {
        StdRng::seed_from_u64(seed)
    }

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn s(v: &str) -> Json {
        Json::Str(v.to_string())
    }

    fn ints(v: &[i64]) -> Json {
        Json::Arr(v.iter().map(|n| Json::Int(*n)).collect())
    }

    // ---------------------------------------------------------- 純関数
    #[test]
    fn calc_total_matches_oracle() {
        // Python版 gambling.py を実行して採取した値
        let cases: Vec<(Vec<i64>, i64)> = vec![
            (vec![], 0),
            (vec![11], 11),
            (vec![11, 11], 12),
            (vec![10, 11], 21),
            (vec![11, 5, 11], 17),
            (vec![1, 2, 3], 6),
            (vec![10, 10, 10], 30),
            (vec![11, 9, 5], 15),
            (vec![11, 11, 11], 13),
            (vec![5, 5, 5, 5], 20),
            (vec![11, 10], 21),
        ];
        for (hand, want) in cases {
            assert_eq!(calc_total(&hand), want, "hand={hand:?}");
        }
    }

    #[test]
    fn reel_weights_matches_oracle() {
        assert_eq!(
            reel_weights(false, false, 0.5),
            [8, 8, 8, 8, 8, 8, 16, 5, 8, 8]
        );
        assert_eq!(
            reel_weights(true, false, 0.5),
            [8, 8, 8, 8, 8, 8, 14, 5, 8, 8]
        );
        assert_eq!(
            reel_weights(false, true, 0.5),
            [8, 8, 8, 8, 8, 8, 8, 5, 8, 8]
        );
        assert_eq!(
            reel_weights(true, true, 0.5),
            [8, 8, 8, 8, 8, 8, 7, 5, 8, 8]
        );
        assert_eq!(
            reel_weights(false, true, 0.1),
            [8, 8, 8, 8, 8, 8, 1, 5, 8, 8]
        );
        assert_eq!(
            reel_weights(false, true, 0.0),
            [8, 8, 8, 8, 8, 8, 1, 5, 8, 8]
        );
    }

    #[test]
    fn fmt_multiplier_matches_oracle() {
        // cog.py の _fmt_multiplier を実行して採取した値
        let cases = [
            (1.0, "1.00"),
            (1.6, "1.60"),
            (2.56, "2.56"),
            (4.096, "4.096"),
            (2.5, "2.50"),
            (10.0, "10.00"),
            (1.23456789, "1.234568"),
            (100.0, "100.00"),
            (1.05, "1.05"),
            (3.0, "3.00"),
            (0.5, "0.50"),
        ];
        for (value, want) in cases {
            assert_eq!(fmt_multiplier(value), want, "value={value}");
        }
    }

    #[test]
    fn double_payable_matches_oracle() {
        // cog.py の _double_payable を実行して採取した値
        assert_eq!(double_payable(100, 2.56, Some(10000)), (256, 256));
        assert_eq!(double_payable(100, 2.56, Some(80)), (256, 180));
        assert_eq!(double_payable(100, 2.56, Some(0)), (256, 100));
        assert_eq!(double_payable(100, 1.0, Some(0)), (100, 100));
        assert_eq!(double_payable(100, 0.5, Some(0)), (50, 50));
        // バンクロール取得失敗（例外）時は倍率どおり
        assert_eq!(double_payable(100, 2.56, None), (256, 256));
    }

    // ---------------------------------------------------------- clean 系
    #[test]
    fn clean_user_matches_oracle() {
        assert_eq!(clean_user(None), UserState::default());
        let partial = obj(vec![
            ("kakuhen", Json::Int(3)),
            ("six_counter", Json::Int(-2)),
            ("lose_streak", Json::Int(0)),
            ("win_streak", Json::Int(5)),
            ("internal_mode", s("FEVER")),
            ("junk", Json::Int(1)),
        ]);
        assert_eq!(
            clean_user(Some(&partial)),
            UserState {
                kakuhen: 3,
                six_counter: 0,
                lose_streak: 0,
                win_streak: 5,
                internal_mode: InternalMode::Fever,
            }
        );
        let bad = obj(vec![("internal_mode", s("XXX")), ("kakuhen", s("a"))]);
        assert_eq!(clean_user(Some(&bad)), UserState::default());
        // Python の isinstance(True, int) は真 → 1 として残る
        let boolval = obj(vec![("kakuhen", Json::Bool(true))]);
        assert_eq!(clean_user(Some(&boolval)).kakuhen, 1);
    }

    #[test]
    fn clean_session_matches_oracle() {
        let slot_ok = obj(vec![
            ("kind", s("slot")),
            ("remaining", Json::Int(5)),
            ("total", Json::Int(10)),
        ]);
        assert_eq!(
            clean_session(Some(&slot_ok)),
            Some(Session::Slot {
                remaining: 5,
                total: 10
            })
        );
        let slot_bad = obj(vec![
            ("kind", s("slot")),
            ("remaining", Json::Int(0)),
            ("total", Json::Int(10)),
        ]);
        assert_eq!(clean_session(Some(&slot_bad)), None);
        let double_ok = obj(vec![
            ("kind", s("double")),
            ("bet", Json::Int(100)),
            ("multiplier", Json::Int(1)),
            ("streak", Json::Int(0)),
        ]);
        assert_eq!(
            clean_session(Some(&double_ok)),
            Some(Session::Double {
                bet: 100,
                multiplier: 1.0,
                streak: 0
            })
        );
        let double_bad = obj(vec![
            ("kind", s("double")),
            ("bet", Json::Int(100)),
            ("multiplier", Json::Float(0.5)),
            ("streak", Json::Int(0)),
        ]);
        assert_eq!(clean_session(Some(&double_bad)), None);
        let bj_ok = obj(vec![
            ("kind", s("blackjack")),
            ("bet", Json::Int(50)),
            ("player", ints(&[10, 5])),
            ("dealer", ints(&[9, 10])),
        ]);
        assert_eq!(
            clean_session(Some(&bj_ok)),
            Some(Session::Blackjack {
                bet: 50,
                player: vec![10, 5],
                dealer: vec![9, 10]
            })
        );
        let bj_bad = obj(vec![
            ("kind", s("blackjack")),
            ("bet", Json::Int(50)),
            ("player", ints(&[10])),
            ("dealer", ints(&[9, 10])),
        ]);
        assert_eq!(clean_session(Some(&bj_bad)), None);
        let unknown = obj(vec![("kind", s("xxx"))]);
        assert_eq!(clean_session(Some(&unknown)), None);
        assert_eq!(clean_session(Some(&Json::Int(42))), None);
    }

    #[test]
    fn clean_duel_matches_oracle() {
        let waiting = obj(vec![
            ("bet", Json::Int(500)),
            ("creator", Json::Int(123)),
            ("created_at", Json::Int(1700000000)),
        ]);
        assert_eq!(
            clean_duel(Some(&waiting)),
            Some(Duel {
                bet: 500,
                creator: "123".to_string(),
                challenger: None,
                hands: vec![],
                stood: vec![],
                state: DuelState::Waiting,
                created_at: 1700000000.0,
            })
        );
        let playing = obj(vec![
            ("bet", Json::Int(500)),
            ("creator", s("a")),
            ("challenger", s("b")),
            (
                "hands",
                obj(vec![
                    ("a", ints(&[10, 5])),
                    ("b", s("xx")),
                    ("7", ints(&[1])),
                ]),
            ),
            ("stood", Json::Arr(vec![s("a"), Json::Int(9)])),
            ("state", s("waiting")),
            ("created_at", s("bad")),
        ]);
        assert_eq!(
            clean_duel(Some(&playing)),
            Some(Duel {
                bet: 500,
                creator: "a".to_string(),
                challenger: Some("b".to_string()),
                hands: vec![("a".to_string(), vec![10, 5]), ("7".to_string(), vec![1]),],
                stood: vec!["a".to_string(), "9".to_string()],
                // state は保存値でなく challenger の有無から導出される
                state: DuelState::Playing,
                created_at: 0.0,
            })
        );
        let bad = obj(vec![("bet", Json::Int(0)), ("creator", s("a"))]);
        assert_eq!(clean_duel(Some(&bad)), None);
        let nocreator = obj(vec![("bet", Json::Int(500))]);
        assert_eq!(clean_duel(Some(&nocreator)), None);
    }

    #[test]
    fn clean_state_matches_oracle() {
        let raw = obj(vec![
            (
                "users",
                obj(vec![
                    (
                        "u1",
                        obj(vec![
                            ("kakuhen", Json::Int(2)),
                            ("internal_mode", s("HELL")),
                        ]),
                    ),
                    ("u2", s("junk")),
                ]),
            ),
            (
                "sessions",
                obj(vec![
                    (
                        "u1",
                        obj(vec![
                            ("kind", s("slot")),
                            ("remaining", Json::Int(3)),
                            ("total", Json::Int(3)),
                        ]),
                    ),
                    ("u2", obj(vec![("kind", s("nope"))])),
                ]),
            ),
            (
                "duels",
                obj(vec![(
                    "u1",
                    obj(vec![("bet", Json::Int(500)), ("creator", s("u1"))]),
                )]),
            ),
        ]);
        let state = clean_state(Some(&raw));
        assert_eq!(state.users["u1"].kakuhen, 2);
        assert_eq!(state.users["u1"].internal_mode, InternalMode::Hell);
        assert_eq!(state.users["u2"], UserState::default());
        assert_eq!(
            state.sessions["u1"],
            Session::Slot {
                remaining: 3,
                total: 3
            }
        );
        assert!(!state.sessions.contains_key("u2"));
        assert_eq!(state.duels["u1"].state, DuelState::Waiting);
        // ストアへ読み込むとそのまま使える
        let mut store = GamblingStore::from_state(state);
        assert_eq!(store.user_state("u1").kakuhen, 2);
        assert_eq!(
            store.session("u1"),
            Some(Session::Slot {
                remaining: 3,
                total: 3
            })
        );
    }

    // ---------------------------------------------------------- slot 精算
    fn settle(st: &mut UserState, reels: &[i64], kakuhen_active: bool) -> SettleOutcome {
        settle_spin(st, reels, kakuhen_active)
    }

    #[test]
    fn settle_pair_pays_base_multiplier() {
        let mut st = UserState::default();
        let out = settle(&mut st, &[3, 3, 1, 2, 4, 5, 9], false);
        assert_eq!(out.max_match, 2);
        assert_eq!(out.matched_number, 3);
        assert_eq!(out.reward, 1100);
        assert!(!out.confiscate);
        assert!(out.events.is_empty());
        assert_eq!(st.lose_streak, 0);
    }

    #[test]
    fn settle_seven3_starts_kakuhen() {
        let mut st = UserState::default();
        let out = settle(&mut st, &[7, 7, 7, 1, 2, 4, 5], false);
        assert_eq!(out.reward, 30000);
        assert_eq!(out.events, ["seven_bonus", "kakuhen_start"]);
        assert_eq!(out.kakuhen, 7);
    }

    #[test]
    fn settle_pity_overrides_reels() {
        let mut st = UserState {
            lose_streak: 3,
            ..Default::default()
        };
        let out = settle(&mut st, &[1, 2, 3, 4, 5, 8, 9], false);
        assert_eq!(out.reward, 50000);
        assert_eq!(out.events, ["pity"]);
        assert_eq!(st.lose_streak, 0);
    }

    #[test]
    fn settle_lose_streak_increments() {
        let mut st = UserState::default();
        settle(&mut st, &[1, 2, 3, 4, 5, 8, 9], false);
        assert_eq!(st.lose_streak, 1);
        let out = settle(&mut st, &[1, 2, 3, 4, 5, 8, 0], false);
        assert_eq!(out.reward, 0);
        assert_eq!(st.lose_streak, 2);
    }

    #[test]
    fn settle_six_penalty_and_confiscate() {
        let mut st = UserState::default();
        let out = settle(&mut st, &[6, 6, 6, 1, 2, 4, 5], false);
        assert_eq!(out.reward, -9000);
        assert_eq!(out.events, ["six_penalty"]);
        assert!(!out.confiscate);
        let out = settle(&mut st, &[6, 6, 6, 6, 6, 1, 2], false);
        assert_eq!(out.reward, 0);
        assert!(out.confiscate);
        assert_eq!(out.events, ["six_confiscate"]);
    }

    #[test]
    fn settle_kakuhen_multiplier() {
        let mut st = UserState {
            kakuhen: 5,
            ..Default::default()
        };
        let out = settle(&mut st, &[3, 3, 1, 2, 4, 5, 9], true);
        assert_eq!(out.reward, 3300);
        assert_eq!(out.events, ["kakuhen_multiplier"]);
        // 終了時デクリメントで 5 → 4
        assert_eq!(out.kakuhen, 4);
    }

    #[test]
    fn settle_kakuhen_six_decrease() {
        let mut st = UserState {
            kakuhen: 5,
            ..Default::default()
        };
        let out = settle(&mut st, &[6, 6, 6, 1, 2, 4, 5], true);
        // 倍率は付かず基本倍率のまま、確変は decrease + 終了時分で 5 → 3
        assert_eq!(out.reward, 6000);
        assert_eq!(out.events, ["kakuhen_decrease"]);
        assert_eq!(out.kakuhen, 3);
    }

    #[test]
    fn settle_kakuhen_seven_extend() {
        let mut st = UserState {
            kakuhen: 5,
            ..Default::default()
        };
        let out = settle(&mut st, &[7, 7, 1, 2, 4, 5, 9], true);
        assert_eq!(out.reward, 16500);
        assert_eq!(
            out.events,
            ["seven_bonus", "kakuhen_multiplier", "kakuhen_extend"]
        );
        // +1 延長 −1 終了時分で 5 のまま
        assert_eq!(out.kakuhen, 5);
    }

    #[test]
    fn settle_kakuhen_super_jackpot() {
        let mut st = UserState {
            kakuhen: 5,
            ..Default::default()
        };
        let out = settle(&mut st, &[7, 7, 7, 7, 7, 7, 7], true);
        assert_eq!(out.reward, 100_000_000);
        assert!(!out.confiscate);
        assert_eq!(
            out.events,
            [
                "seven_bonus",
                "kakuhen_start",
                "kakuhen_multiplier",
                "kakuhen_extend",
                "super_jackpot"
            ]
        );
        // kakuhen_start で 7 に再設定、+1 延長、−1 終了時分
        assert_eq!(out.kakuhen, 7);
    }

    #[test]
    fn settle_kakuhen_end() {
        let mut st = UserState {
            kakuhen: 1,
            ..Default::default()
        };
        let out = settle(&mut st, &[1, 2, 3, 4, 5, 8, 9], true);
        assert_eq!(out.events, ["kakuhen_end"]);
        assert_eq!(out.kakuhen, 0);
        assert_eq!(st.lose_streak, 1);
    }

    // ---------------------------------------------------------- slot ストア
    #[test]
    fn slot_start_validation() {
        let mut store = GamblingStore::new();
        assert_eq!(
            store.start_slot("u", 9).unwrap_err(),
            "回数は10〜1000回で指定してください。"
        );
        assert_eq!(
            store.start_slot("u", 1001).unwrap_err(),
            "回数は10〜1000回で指定してください。"
        );
        assert_eq!(
            store.start_slot("u", 10).unwrap(),
            Session::Slot {
                remaining: 10,
                total: 10
            }
        );
        assert_eq!(
            store.start_slot("u", 10).unwrap_err(),
            "進行中のゲームがあります。先にそちらを終えてください。"
        );
        // 範囲チェックが重複チェックより先
        assert_eq!(
            store.start_slot("u", 9).unwrap_err(),
            "回数は10〜1000回で指定してください。"
        );
    }

    #[test]
    fn spin_slot_without_session_errors() {
        let mut store = GamblingStore::new();
        let mut r = rng(1);
        assert_eq!(
            store.spin_slot(&mut r, "u", false, 0.5).unwrap_err(),
            "スロットのセッションがありません。"
        );
    }

    #[test]
    fn spin_slot_pity_is_deterministic() {
        let mut store = GamblingStore::new();
        store.users.insert(
            "u".to_string(),
            UserState {
                lose_streak: 3,
                ..Default::default()
            },
        );
        store.start_slot("u", 10).unwrap();
        let mut r = rng(42);
        let result = store.spin_slot(&mut r, "u", false, 0.5).unwrap();
        // 天井はリールによらず確定する
        assert_eq!(result.reward, 50000);
        assert_eq!(result.events, ["pity"]);
        assert_eq!(result.remaining, 9);
        assert_eq!(result.total, 10);
        assert!(!result.finished);
        assert_eq!(store.user_state("u").lose_streak, 0);
    }

    #[test]
    fn spin_slot_session_lifecycle() {
        let mut store = GamblingStore::new();
        store.start_slot("u", 10).unwrap();
        let mut r = rng(7);
        for i in 0..10 {
            let result = store.spin_slot(&mut r, "u", false, 0.5).unwrap();
            assert_eq!(result.reels.len(), 7);
            assert_eq!(result.finished, i == 9);
            assert_eq!(result.remaining, 9 - i);
        }
        assert_eq!(store.session("u"), None);
        assert_eq!(
            store.spin_slot(&mut r, "u", false, 0.5).unwrap_err(),
            "スロットのセッションがありません。"
        );
    }

    #[test]
    fn draw_reels_force_six_fixes_first_five() {
        let mut r = rng(3);
        let weights = reel_weights(false, false, 0.5);
        let reels = GamblingStore::draw_reels(&mut r, &weights, true);
        assert_eq!(reels.len(), 7);
        assert_eq!(reels[..5], [6, 6, 6, 6, 6]);
        let reels = GamblingStore::draw_reels(&mut r, &weights, false);
        assert_eq!(reels.len(), 7);
        assert!(reels.iter().all(|d| (0..=9).contains(d)));
    }

    #[test]
    fn spin_slot_kakuhen_increments_six_counter() {
        let mut store = GamblingStore::new();
        store.users.insert(
            "u".to_string(),
            UserState {
                kakuhen: 3,
                six_counter: 10,
                ..Default::default()
            },
        );
        store.start_slot("u", 100).unwrap();
        let mut r = rng(5);
        store.spin_slot(&mut r, "u", false, 0.5).unwrap();
        // 確変中スピンでは six_counter が +1 される（原典オラクル準拠）
        assert_eq!(store.user_state("u").six_counter, 11);
    }

    #[test]
    fn spin_slot_force_six_resets_counter() {
        let mut store = GamblingStore::new();
        // six_counter × 0.01 >= 1 ならリセット判定は必ず通る
        store.users.insert(
            "u".to_string(),
            UserState {
                six_counter: 1_000_000,
                ..Default::default()
            },
        );
        store.start_slot("u", 100).unwrap();
        // StdRng seed 2 の f64 列は [0.2973, 0.0175] で両判定を通る
        let mut r = rng(2);
        let result = store.spin_slot(&mut r, "u", false, 0.5).unwrap();
        assert_eq!(store.user_state("u").six_counter, 0);
        // force が通るため先頭5リールが6 → 没収イベント
        assert_eq!(result.reels[..5], [6, 6, 6, 6, 6]);
        assert!(result.confiscate);
        assert_eq!(result.events, ["six_confiscate"]);
    }

    // ---------------------------------------------------------- double
    #[test]
    fn double_start_and_session_errors() {
        let mut store = GamblingStore::new();
        let mut r = rng(1);
        assert_eq!(
            store.start_double("u", 0).unwrap_err(),
            "ベットは1 AGO以上で指定してください。"
        );
        assert_eq!(
            store.double_go(&mut r, "u").unwrap_err(),
            "ダブルアップのセッションがありません。"
        );
        assert_eq!(
            store.double_cashout("u").unwrap_err(),
            "ダブルアップのセッションがありません。"
        );
        store.start_double("u", 100).unwrap();
        assert_eq!(
            store.start_double("u", 100).unwrap_err(),
            "進行中のゲームがあります。先にそちらを終えてください。"
        );
    }

    #[test]
    fn double_win_streak_and_cashout_matches_oracle() {
        // StdRng seed 3 の f64 列は [0.0952, 0.3525, ...] で 0.60 を下回る
        let mut store = GamblingStore::new();
        let mut r = rng(3);
        store.start_double("u", 100).unwrap();
        let go1 = store.double_go(&mut r, "u").unwrap();
        assert!(go1.win);
        assert_eq!(go1.multiplier, 1.6);
        assert_eq!(go1.streak, 1);
        assert_eq!(go1.current_value, 160);
        assert!(!go1.finished);
        let go2 = store.double_go(&mut r, "u").unwrap();
        assert!(go2.win);
        assert_eq!(go2.multiplier, 2.5600000000000005);
        assert_eq!(go2.current_value, 256);
        let cash = store.double_cashout("u").unwrap();
        assert_eq!(cash.payout, 256);
        assert_eq!(cash.streak, 2);
        assert_eq!(store.session("u"), None);
        assert_eq!(store.user_state("u").win_streak, 2);
    }

    #[test]
    fn double_lose_transitions_hell_then_charge() {
        // StdRng seed 1 の初回 f64 は 0.9742 で 0.75 以上 → どちらの勝率でも負け
        let mut store = GamblingStore::new();
        let want_modes = [
            InternalMode::Normal,
            InternalMode::Normal,
            InternalMode::Hell,
            InternalMode::Hell,
            InternalMode::Hell,
            InternalMode::Charge,
        ];
        for (i, want_mode) in want_modes.iter().enumerate() {
            store.start_double("u", 10).unwrap();
            let mut r = rng(1);
            let go = store.double_go(&mut r, "u").unwrap();
            assert!(!go.win);
            assert!(go.finished);
            assert_eq!(go.current_value, 10);
            let st = store.user_state("u");
            assert_eq!(st.lose_streak, (i + 1) as i64);
            assert_eq!(st.win_streak, 0);
            assert_eq!(st.internal_mode, *want_mode, "after {} loses", i + 1);
            assert_eq!(store.session("u"), None);
        }
    }

    #[test]
    fn double_charge_to_fever_and_exit() {
        let mut store = GamblingStore::new();
        store.users.insert(
            "u".to_string(),
            UserState {
                internal_mode: InternalMode::Charge,
                ..Default::default()
            },
        );
        assert_eq!(store.internal_rate("u"), 0.60);
        store.start_double("u", 10).unwrap();
        // CHARGE で勝つと FEVER へ
        let mut r = rng(3);
        let go = store.double_go(&mut r, "u").unwrap();
        assert!(go.win);
        assert_eq!(store.user_state("u").internal_mode, InternalMode::Fever);
        assert_eq!(store.internal_rate("u"), 0.75);
        // FEVER 中は 0.6313（0.60〜0.75）でも勝つ
        let mut r = rng(99);
        let go = store.double_go(&mut r, "u").unwrap();
        assert!(go.win);
        assert_eq!(store.user_state("u").win_streak, 2);
        // 連勝3で NORMAL へ戻り win_streak リセット
        let mut r = rng(3);
        let go = store.double_go(&mut r, "u").unwrap();
        assert!(go.win);
        let st = store.user_state("u");
        assert_eq!(st.internal_mode, InternalMode::Normal);
        assert_eq!(st.win_streak, 0);
        assert_eq!(store.internal_rate("u"), 0.60);
    }

    #[test]
    fn double_fever_rate_boundary() {
        // 同じ 0.6313 でも NORMAL では負ける
        let mut store = GamblingStore::new();
        store.start_double("u", 10).unwrap();
        let mut r = rng(99);
        let go = store.double_go(&mut r, "u").unwrap();
        assert!(!go.win);
    }

    #[test]
    fn double_cashout_over_threshold_goes_hell() {
        let mut store = GamblingStore::new();
        store.start_double("u", 1000).unwrap();
        let mut r = rng(3);
        store.double_go(&mut r, "u").unwrap();
        let cash = store.double_cashout("u").unwrap();
        assert_eq!(cash.payout, 1600);
        // 500 超のキャッシュアウトで HELL 落ち
        assert_eq!(store.user_state("u").internal_mode, InternalMode::Hell);
        assert_eq!(store.internal_rate("u"), 0.60);
    }

    // ---------------------------------------------------------- blackjack
    fn insert_blackjack(store: &mut GamblingStore, bet: i64, player: &[i64], dealer: &[i64]) {
        store.sessions.insert(
            "u".to_string(),
            Session::Blackjack {
                bet,
                player: player.to_vec(),
                dealer: dealer.to_vec(),
            },
        );
    }

    #[test]
    fn blackjack_start_and_session_errors() {
        let mut store = GamblingStore::new();
        let mut r = rng(1);
        assert_eq!(
            store.start_blackjack(&mut r, "u", 5).unwrap_err(),
            "ベットは10 AGO以上で指定してください。"
        );
        assert_eq!(
            store.blackjack_hit(&mut r, "u").unwrap_err(),
            "ブラックジャックのセッションがありません。"
        );
        assert_eq!(
            store.blackjack_stand(&mut r, "u").unwrap_err(),
            "ブラックジャックのセッションがありません。"
        );
        let session = store.start_blackjack(&mut r, "u", 100).unwrap();
        match session {
            Session::Blackjack {
                bet,
                player,
                dealer,
            } => {
                assert_eq!(bet, 100);
                assert_eq!(player.len(), 2);
                assert_eq!(dealer.len(), 2);
                assert!(player
                    .iter()
                    .chain(&dealer)
                    .all(|c| CARD_VALUES.contains(c)));
            }
            _ => panic!("blackjack session expected"),
        }
    }

    #[test]
    fn blackjack_hit_bust_matches_oracle() {
        // StdRng seed 5 の gen_range(0..13) 初回は 4 → カード 5
        let mut store = GamblingStore::new();
        insert_blackjack(&mut store, 100, &[10, 9], &[8, 7]);
        let mut r = rng(5);
        let hit = store.blackjack_hit(&mut r, "u").unwrap();
        assert_eq!(hit.player, [10, 9, 5]);
        assert_eq!(hit.dealer_first, 8);
        assert_eq!(hit.total, 24);
        assert!(hit.bust);
        assert_eq!(hit.payout, 0);
        assert_eq!(store.session("u"), None);
    }

    #[test]
    fn blackjack_stand_outcomes_match_oracle() {
        // win: 18 vs 17（ディーラーは引かない）
        let mut store = GamblingStore::new();
        insert_blackjack(&mut store, 100, &[10, 8], &[10, 7]);
        let mut r = rng(1);
        let stand = store.blackjack_stand(&mut r, "u").unwrap();
        assert_eq!(stand.outcome, BjOutcome::Win);
        assert_eq!(stand.outcome.as_str(), "win");
        assert_eq!(stand.payout, 200);
        assert_eq!(stand.player_total, 18);
        assert_eq!(stand.dealer_total, 17);
        assert_eq!(store.session("u"), None);

        // push: 19 vs 19
        let mut store = GamblingStore::new();
        insert_blackjack(&mut store, 100, &[10, 9], &[9, 10]);
        let mut r = rng(1);
        let stand = store.blackjack_stand(&mut r, "u").unwrap();
        assert_eq!(stand.outcome, BjOutcome::Push);
        assert_eq!(stand.payout, 100);

        // lose: 20 vs 21（ディーラー 16 → 5 を引く）
        let mut store = GamblingStore::new();
        insert_blackjack(&mut store, 100, &[10, 10], &[10, 6]);
        let mut r = rng(5);
        let stand = store.blackjack_stand(&mut r, "u").unwrap();
        assert_eq!(stand.dealer, [10, 6, 5]);
        assert_eq!(stand.dealer_total, 21);
        assert_eq!(stand.outcome, BjOutcome::Lose);
        assert_eq!(stand.payout, 0);

        // dealer bust: 19 vs 26（ディーラー 16 → 10 を引く）
        let mut store = GamblingStore::new();
        insert_blackjack(&mut store, 100, &[10, 9], &[10, 6]);
        let mut r = rng(38);
        let stand = store.blackjack_stand(&mut r, "u").unwrap();
        assert_eq!(stand.dealer, [10, 6, 10]);
        assert_eq!(stand.dealer_total, 26);
        assert_eq!(stand.outcome, BjOutcome::Win);
        assert_eq!(stand.payout, 200);
    }

    // ---------------------------------------------------------- duel
    fn insert_duel(store: &mut GamblingStore, a_hand: &[i64], b_hand: &[i64]) {
        store.duels.insert(
            "a".to_string(),
            Duel {
                bet: 500,
                creator: "a".to_string(),
                challenger: Some("b".to_string()),
                hands: vec![
                    ("a".to_string(), a_hand.to_vec()),
                    ("b".to_string(), b_hand.to_vec()),
                ],
                stood: vec![],
                state: DuelState::Playing,
                created_at: 0.0,
            },
        );
    }

    #[test]
    fn duel_create_and_join_flow() {
        let mut store = GamblingStore::new();
        assert_eq!(
            store.create_duel("a", 100, 1700000000.0).unwrap_err(),
            "ベットは500 AGO以上で指定してください。"
        );
        let created = store.create_duel("a", 500, 1700000000.0).unwrap();
        assert_eq!(created.id, "a");
        assert_eq!(created.state, DuelState::Waiting);
        assert_eq!(created.created_at, 1700000000.0);
        assert!(created.totals.is_empty());
        assert_eq!(
            store.create_duel("a", 500, 1700000000.0).unwrap_err(),
            "すでに参加中の対決があります。"
        );
        assert_eq!(store.open_duels().len(), 1);
        let mut r = rng(1);
        assert_eq!(
            store.join_duel(&mut r, "a", "a").unwrap_err(),
            "自分の対決には参加できません。"
        );
        let joined = store.join_duel(&mut r, "a", "b").unwrap();
        assert_eq!(joined.state, DuelState::Playing);
        assert_eq!(joined.challenger.as_deref(), Some("b"));
        assert_eq!(joined.hands.len(), 2);
        for (uid, hand) in &joined.hands {
            assert_eq!(hand.len(), 2);
            let total = joined
                .totals
                .iter()
                .find(|(id, _)| id == uid)
                .map(|(_, t)| *t)
                .unwrap();
            assert_eq!(total, calc_total(hand));
        }
        assert!(store.open_duels().is_empty());
        assert!(store.duel_of("b").is_some());
        // 開始済みへの参加はエラー
        assert_eq!(
            store.join_duel(&mut r, "a", "c").unwrap_err(),
            "その対決はもう始まっています。"
        );
    }

    #[test]
    fn duel_stand_settle_matches_oracle() {
        let mut store = GamblingStore::new();
        insert_duel(&mut store, &[10, 8], &[10, 9]);
        match store.duel_stand("a").unwrap() {
            DuelAction::Ongoing(snap) => {
                assert_eq!(snap.stood, ["a"]);
                assert_eq!(snap.totals, [("a".to_string(), 18), ("b".to_string(), 19)]);
            }
            _ => panic!("ongoing expected"),
        }
        match store.duel_stand("b").unwrap() {
            DuelAction::Finished(fin) => {
                assert_eq!(fin.winner.as_deref(), Some("b"));
                assert!(!fin.draw);
                assert_eq!(fin.bet, 500);
                assert_eq!(fin.totals, [("a".to_string(), 18), ("b".to_string(), 19)]);
            }
            _ => panic!("finished expected"),
        }
        assert!(store.duel_of("a").is_none());
    }

    #[test]
    fn duel_hit_bust_matches_oracle() {
        // StdRng seed 38 の gen_range(0..13) 初回は 9 → カード 10
        let mut store = GamblingStore::new();
        insert_duel(&mut store, &[10, 9], &[5, 6]);
        let mut r = rng(38);
        match store.duel_hit(&mut r, "a").unwrap() {
            DuelAction::Finished(fin) => {
                assert_eq!(fin.winner.as_deref(), Some("b"));
                assert_eq!(fin.bust.as_deref(), Some("a"));
                assert_eq!(fin.totals, [("a".to_string(), 29), ("b".to_string(), 11)]);
            }
            _ => panic!("finished expected"),
        }
    }

    #[test]
    fn duel_hit_21_auto_stands_and_draws() {
        // StdRng seed 2 の gen_range(0..13) 初回は 0 → カード 1
        let mut store = GamblingStore::new();
        insert_duel(&mut store, &[10, 10], &[10, 10]);
        let mut r = rng(2);
        match store.duel_hit(&mut r, "a").unwrap() {
            DuelAction::Ongoing(snap) => {
                assert_eq!(snap.stood, ["a"]);
                assert_eq!(snap.totals, [("a".to_string(), 21), ("b".to_string(), 20)]);
            }
            _ => panic!("ongoing expected"),
        }
        let mut r = rng(2);
        assert_eq!(
            store.duel_hit(&mut r, "a").unwrap_err(),
            "すでにスタンドしています。"
        );
        let mut r = rng(2);
        match store.duel_hit(&mut r, "b").unwrap() {
            DuelAction::Finished(fin) => {
                assert!(fin.draw);
                assert_eq!(fin.winner, None);
                assert_eq!(fin.totals, [("a".to_string(), 21), ("b".to_string(), 21)]);
            }
            _ => panic!("finished expected"),
        }
    }

    #[test]
    fn duel_cancel_waiting_and_playing() {
        let mut store = GamblingStore::new();
        store.create_duel("x", 500, 0.0).unwrap();
        // 参加していないユーザーは対象なし
        assert_eq!(
            store.cancel_duel("y").unwrap_err(),
            "参加中の対決がありません。"
        );
        // 対戦開始前のヒットはエラー
        let mut r = rng(1);
        assert_eq!(
            store.duel_hit(&mut r, "x").unwrap_err(),
            "対決はまだ始まっていません。"
        );
        let cancel = store.cancel_duel("x").unwrap();
        assert_eq!(cancel.state, DuelState::Waiting);
        assert_eq!(
            cancel.refunds,
            [Refund {
                user_id: "x".to_string(),
                kind: "bj_duel",
                amount: 500
            }]
        );
        assert!(cancel.result.is_none());

        // 対戦中の中断は中断側の敗北
        let mut store = GamblingStore::new();
        insert_duel(&mut store, &[10, 8], &[10, 9]);
        let cancel = store.cancel_duel("b").unwrap();
        assert_eq!(cancel.state, DuelState::Playing);
        assert!(cancel.refunds.is_empty());
        assert_eq!(cancel.forfeited_by.as_deref(), Some("b"));
        let result = cancel.result.unwrap();
        assert_eq!(result.winner.as_deref(), Some("a"));
        assert_eq!(result.forfeited_by.as_deref(), Some("b"));
        // 決着後は対象なし
        assert_eq!(
            store.duel_stand("a").unwrap_err(),
            "参加中の対決がありません。"
        );
    }

    // ---------------------------------------------------------- refunds / dice
    #[test]
    fn orphaned_refunds_match_oracle() {
        let mut store = GamblingStore::new();
        store.start_slot("u1", 10).unwrap();
        store.start_double("u2", 300).unwrap();
        store.sessions.insert(
            "u3".to_string(),
            Session::Blackjack {
                bet: 200,
                player: vec![10, 9],
                dealer: vec![8, 7],
            },
        );
        store.create_duel("u4", 500, 0.0).unwrap();
        store.create_duel("u5", 700, 0.0).unwrap();
        let mut r = rng(1);
        store.join_duel(&mut r, "u5", "u6").unwrap();
        let mut refunds = store.orphaned_refunds();
        refunds.sort_by(|a, b| a.user_id.cmp(&b.user_id));
        assert_eq!(
            refunds,
            [
                Refund {
                    user_id: "u1".to_string(),
                    kind: "slot",
                    amount: 10000
                },
                Refund {
                    user_id: "u2".to_string(),
                    kind: "double",
                    amount: 300
                },
                Refund {
                    user_id: "u3".to_string(),
                    kind: "blackjack",
                    amount: 200
                },
                Refund {
                    user_id: "u4".to_string(),
                    kind: "bj_duel",
                    amount: 500
                },
                Refund {
                    user_id: "u5".to_string(),
                    kind: "bj_duel",
                    amount: 700
                },
                Refund {
                    user_id: "u6".to_string(),
                    kind: "bj_duel",
                    amount: 700
                },
            ]
        );
        // 取り出した分は消える
        assert!(store.orphaned_refunds().is_empty());
        assert_eq!(store.session("u1"), None);
        assert!(store.duel_of("u5").is_none());
    }

    #[test]
    fn dice_validation_and_roll() {
        let store = GamblingStore::new();
        let mut r = rng(9);
        assert_eq!(
            store.play_dice(&mut r, 4, 1).unwrap_err(),
            "範囲は5〜10000で指定してください。"
        );
        assert_eq!(
            store.play_dice(&mut r, 10001, 1).unwrap_err(),
            "範囲は5〜10000で指定してください。"
        );
        assert_eq!(
            store.play_dice(&mut r, 10, 11).unwrap_err(),
            "予想は範囲内の数字で指定してください。"
        );
        assert_eq!(
            store.play_dice(&mut r, 10, 0).unwrap_err(),
            "予想は範囲内の数字で指定してください。"
        );
        // StdRng seed 9 の gen_range(1..=10) 初回は 7
        let mut r = rng(9);
        let hit = store.play_dice(&mut r, 10, 7).unwrap();
        assert_eq!(hit.rolled, 7);
        assert!(hit.hit);
        let mut r = rng(9);
        let miss = store.play_dice(&mut r, 10, 3).unwrap();
        assert_eq!(miss.rolled, 7);
        assert!(!miss.hit);
    }

    #[test]
    fn user_state_defaults_and_rate() {
        let mut store = GamblingStore::new();
        assert_eq!(store.user_state("new"), UserState::default());
        assert_eq!(store.internal_rate("new"), DOUBLE_RATE_NORMAL);
        assert_eq!(store.user_state("new").internal_mode.as_str(), "NORMAL");
    }
}
