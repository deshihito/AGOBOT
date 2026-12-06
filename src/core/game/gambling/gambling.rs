//! ギャンブル系（スロット／ダブルアップ／ブラックジャック／ダイス）の単一の置き場。
//!
//! パンBot 資産移植の追加フェーズ。原典（単一ファイル main.py）のギャンブルは
//! 「見えない内部状態で中毒性を作る」設計が核で、今回はユーザーの指示により
//! 内部状態ごと原典に近い仕様で移植する:
//!
//! - slot7: 7リール、1回 SLOT_BET 固定・回数分を先払い。内部状態として
//!   確変 ``kakuhen``（残り回数）、6の出現カウンタ ``six_counter``、
//!   連敗 ``lose_streak`` / 連勝 ``win_streak`` をユーザー単位で永続化する
//! - double: 原典 DoubleView の GO / CASHOUT。内部モード ``internal_mode``
//!   （NORMAL / HELL / CHARGE / FEVER）で勝率が変わる（FEVER 0.75、他 0.60）。
//!   internal_mode・連敗・連勝は slot7 と共有の内部状態
//! - blackjack: 原典 BlackjackView の対NPC戦（ヒット／スタンド）
//! - dice: 原典の数字当てベット（既存 cogs/dice.py の NdM 表記ローラーは
//!   賭けなしのユーティリティで、こちらとは別物）
//!
//! 原典との差分（AGO 側の都合で変えた点）:
//! - 通貨はチップではなく AGO コインに一本化（Phase 1 の決定で賭け専用
//!   チップは導入しない）。slot7 は原典がコイン建ての blackjack / double と
//!   同じくコインで回す
//! - 原典のアイテム連動（お祓い棒／悪魔的な報酬／神がかり／安牌なギャンブル／
//!   やっぱナシ）は、対応するアイテムが AGO 側に無いため持ち込まない
//! - 原典の global_pool / economy_coin への還流は AGO には無いため行わない
//!   （配当は wallet から直接出し入れする）
//! - セッション（先払い済みスロット、先行ベット済みの double / blackjack）は
//!   このストアに永続化し、Bot 再起動時は未完了セッションのベットを
//!   ``pop_orphaned_sessions`` で返金対象として取り出す（cogs/gambling.py が
//!   起動後に返金を実行する。core/game/hub/game_restore.py の「スナップショットが
//!   あれば常に reconcile する」流儀）
//!
//! このモジュールが持つのは定数・内部状態・セッション・抽選と判定まで。
//! コインの実移動は呼び出し側が wallet の安全な経路（_change_balance の
//! CAS）で行い、transaction_history に gamble_slot / gamble_double /
//! gamble_blackjack / gamble_dice の理由コードを残す。保存は
//! core/general/circulation/steal.py と同じ流儀: 専用 JSON（既定 data/gambling.json、
//! 環境変数 GAMBLING_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:40:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:42:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:44:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:46:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:47:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:48:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:50:0)

// UNIMPLEMENTED: import core.store_flush (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:52:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:53:0)

// UNIMPLEMENTED: import core.general.items.items (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:54:0)

const SLOT_BET: i64 = 1000;

const SLOT_MIN_SPINS: i64 = 10;

const SLOT_MAX_SPINS: i64 = 1000;

const SLOT_BASE_MULTIPLIERS: &[(i64, f64)] =
    &[(2, 1.1), (3, 6), (4, 25), (5, 120), (6, 500), (7, 2000)];

const SLOT_PITY_STREAK: i64 = 3;

const SLOT_PITY_MULTIPLIER: i64 = 50;

const SLOT_SEVEN_BONUS: i64 = 5;

const SLOT_KAKUHEN_SPINS: i64 = 7;

const SLOT_KAKUHEN_MULTIPLIER: i64 = 3;

const SLOT_SUPER_JACKPOT_MULTIPLIER: i64 = 100000;

const SLOT_SIX_PENALTY_MULTIPLIER: i64 = 9;

const SLOT_WEIGHT_SIX_NORMAL: i64 = 16;

const SLOT_WEIGHT_SIX_KAKUHEN: i64 = 14;

const SLOT_WEIGHT_SEVEN: i64 = 5;

const SLOT_WEIGHT_OTHER: i64 = 8;

const SIX_COUNTER_RATE: f64 = 0.01;

const FORCE_SIX_PROBABILITY: f64 = 0.5;

const DOUBLE_MIN_BET: i64 = 1;

const DOUBLE_MULTIPLIER_STEP: f64 = 1.6;

const DOUBLE_RATE_NORMAL: f64 = 0.6;

const DOUBLE_RATE_FEVER: f64 = 0.75;

const DOUBLE_HELL_LOSE_STREAK: i64 = 3;

const DOUBLE_CHARGE_LOSE_STREAK: i64 = 6;

const DOUBLE_FEVER_EXIT_WIN_STREAK: i64 = 3;

const DOUBLE_HELL_PAYOUT_THRESHOLD: i64 = 500;

const BLACKJACK_MIN_BET: i64 = 10;

const CARD_VALUES: (
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
) = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 10);

const DEALER_STAND_TOTAL: i64 = 17;

const DUEL_MIN_BET: i64 = 500;

const DUEL_HISTORY_REASON: &str = "gamble_bj_duel";

const DICE_MIN_BET: i64 = 10;

const DICE_MIN_MAX: i64 = 5;

const DICE_MAX_MAX: i64 = 10000;

const FLUSH_EVERY_EVENTS: i64 = 20;

const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

const INTERNAL_MODES: (&str, &str, &str, &str) = ("NORMAL", "HELL", "CHARGE", "FEVER");

const SESSION_KINDS: (&str, &str, &str) = ("slot", "double", "blackjack");

fn calc_total(hand: Vec<i64>) -> i64 {
    "手札の合計（原典 calc_total: 21超なら11を1に読み替える）。\n\n    原典の draw_card は11を出さないため通常は素の合計だが、原典の\n    読み替えロジック自体はそのまま持ってくる。\n    ";
    let mut cards = list(hand);
    let mut total = sum(cards);
    while total > 21 && cards.contains(&11) {
        cards[(cards.index(11)) as usize] = 1;
        total = sum(cards);
    }
    total
}

fn _reel_weights(kakuhen: bool, six_suppressed: bool, six_multiplier: f64) -> Vec<i64> {
    "数字0〜9のリール重み（原典 wl）。\n\n    six_suppressed（お祓い棒 S6-4）が真なら「6」の重みを倍率で下げる\n    （最小1）。倍率は items 側の定数を呼び出し側が渡す。\n    ";
    let mut six = if kakuhen {
        SLOT_WEIGHT_SIX_KAKUHEN
    } else {
        SLOT_WEIGHT_SIX_NORMAL
    };
    if six_suppressed {
        six = std::cmp::max(1, ((six as f64) * six_multiplier as i64));
    }
    vec![SLOT_WEIGHT_OTHER] * 6 + vec![six, SLOT_WEIGHT_SEVEN] + vec![SLOT_WEIGHT_OTHER] * 2
}

fn _empty_user() -> HashMap<String, Any> {
    HashMap::from([
        ("kakuhen", 0),
        ("six_counter", 0),
        ("lose_streak", 0),
        ("win_streak", 0),
        ("internal_mode", "NORMAL"),
    ])
}

fn _clean_user(raw: Any) -> HashMap<String, Any> {
    let mut user = _empty_user();
    if !isinstance(raw, dict) {
        return user;
    }
    for key in ("kakuhen", "six_counter", "lose_streak", "win_streak") {
        let mut value = raw.get(key);
        if isinstance(value, int) && value > 0 {
            user.insert(key, value);
        }
    }
    let mut mode = raw.get("internal_mode");
    if INTERNAL_MODES.contains(&mode) {
        user.insert("internal_mode", mode);
    }
    user
}

fn _clean_session(raw: Any) -> Option<HashMap<String, Any>> {
    if !isinstance(raw, dict) {
        return None;
    }
    let mut kind = raw.get("kind");
    if kind == "slot" {
        let mut remaining = raw.get("remaining");
        let mut total = raw.get("total");
        if isinstance(remaining, int) && remaining > 0 && isinstance(total, int) {
            return Some(HashMap::from([
                ("kind", "slot"),
                ("remaining", remaining),
                ("total", total),
            ]));
        }
        return None;
    }
    if kind == "double" {
        let mut bet = raw.get("bet");
        let mut multiplier = raw.get("multiplier");
        let mut streak = raw.get("streak");
        if isinstance(bet, int)
            && bet > 0
            && isinstance(multiplier, (int, float))
            && multiplier >= 1.0
            && isinstance(streak, int)
            && streak >= 0
        {
            return Some(HashMap::from([
                ("kind", "double"),
                ("bet", bet),
                ("multiplier", (multiplier as f64)),
                ("streak", streak),
            ]));
        }
        return None;
    }
    if kind == "blackjack" {
        bet = raw.get("bet");
        let mut player = raw.get("player");
        let mut dealer = raw.get("dealer");
        if isinstance(bet, int)
            && bet > 0
            && isinstance(player, list)
            && (player.len() as i64) >= 2
            && player.iter().all(|c| isinstance(*c, int))
            && isinstance(dealer, list)
            && (dealer.len() as i64) >= 2
            && dealer.iter().all(|c| isinstance(*c, int))
        {
            return Some(HashMap::from([
                ("kind", "blackjack"),
                ("bet", bet),
                ("player", list(player)),
                ("dealer", list(dealer)),
            ]));
        }
        return None;
    }
    None
}

fn _clean_duel(raw: Any) -> Option<HashMap<String, Any>> {
    if !isinstance(raw, dict) {
        return None;
    }
    let mut bet = raw.get("bet");
    let mut creator = raw.get("creator");
    if !isinstance(bet, int) && bet > 0 && creator {
        return None;
    }
    let mut challenger = raw.get("challenger");
    let mut hands_raw = raw.get("hands");
    let mut hands: HashMap<String, Vec<i64>> = HashMap::new();
    if isinstance(hands_raw, dict) {
        for (uid, cards) in hands_raw.items() {
            if isinstance(cards, list) && cards.iter().all(|c| isinstance(*c, int)) {
                hands.insert((uid.to_string()), list(cards));
            }
        }
    }
    let mut stood_raw = raw.get("stood");
    let mut stood = if isinstance(stood_raw, list) {
        stood_raw.iter().map(|u| (*u.to_string())).collect()
    } else {
        vec![]
    };
    let mut created = raw.get("created_at");
    Some(HashMap::from([
        ("bet", (bet as i64)),
        ("creator", (creator.to_string())),
        (
            "challenger",
            if challenger {
                (challenger.to_string())
            } else {
                ()
            },
        ),
        ("hands", hands),
        ("stood", stood),
        ("state", if challenger { "playing" } else { "waiting" }),
        (
            "created_at",
            if isinstance(created, (int, float)) {
                (created as f64)
            } else {
                0.0
            },
        ),
    ]))
}

fn _empty_state() -> HashMap<String, Any> {
    HashMap::from([
        ("users", HashMap::new()),
        ("sessions", HashMap::new()),
        ("duels", HashMap::new()),
    ])
}

fn _clean_state(raw: Any) -> HashMap<String, Any> {
    let mut state = _empty_state();
    if !isinstance(raw, dict) {
        return state;
    }
    let mut users = raw.get("users");
    if isinstance(users, dict) {
        for (uid, entry) in users.items() {
            state["users"][(uid.to_string()) as usize] = _clean_user(entry);
        }
    }
    let mut sessions = raw.get("sessions");
    if isinstance(sessions, dict) {
        for (uid, entry) in sessions.items() {
            let mut cleaned = _clean_session(entry);
            if cleaned != () {
                state["sessions"][(uid.to_string()) as usize] = cleaned;
            }
        }
    }
    let mut duels = raw.get("duels");
    if isinstance(duels, dict) {
        for (key, entry) in duels.items() {
            cleaned = _clean_duel(entry);
            if cleaned != () {
                state["duels"][(key.to_string()) as usize] = cleaned;
            }
        }
    }
    state
}

fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("GAMBLING_DATA_PATH") || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class GamblingStore: inheritance from DirtyFlushMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/gambling.py:294:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _DEFAULT_PATH = data_paths.data_path("gambling.json");
    let mut _STRAY_PATH = data_paths.stray_path(
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .join("gambling.py"),
        "gambling.json",
    );
}
