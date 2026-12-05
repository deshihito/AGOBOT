//! ステーション系パネル群の状態と HTML 生成（原本 WorldBox*Panel.tsx 群の移植）。
//! 取得・送信・イベント委譲は worldbox.rs 側が担い、ここは純粋関数だけを持つ。

use crate::wb_items::{item_by_id, ITEMS};
use serde_json::Value;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// 共通ヘルパー
// ---------------------------------------------------------------------------

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// JS の Number.prototype.toLocaleString()（en-US 桁区切り）相当。
pub fn fmt_num(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

pub fn jnum(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| x.as_f64())
}
pub fn ji(v: &Value, key: &str) -> i64 {
    jnum(v, key).map(|n| n as i64).unwrap_or(0)
}
pub fn jstr(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}
pub fn jbool(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
pub fn jarr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

/// ItemSlotGrid.tsx の ItemSlot 相当（48px、badge は右下個数 or 文字列）。
pub fn slot_html(
    item_id: &str,
    count: Option<i64>,
    badge: Option<&str>,
    selected: bool,
    disabled: bool,
    act: &str,
    act_arg: &str,
) -> String {
    let def = item_by_id(item_id);
    let name = def.map(|d| d.name).unwrap_or(item_id);
    let icon = def.and_then(|d| d.icon());
    let mut style = String::from(
        "width:48px;height:48px;min-width:48px;min-height:48px;padding:4px;border-radius:10px;\
         border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);\
         position:relative;display:inline-flex;align-items:center;justify-content:center;cursor:pointer",
    );
    if selected {
        style = "width:48px;height:48px;min-width:48px;min-height:48px;padding:4px;border-radius:10px;\
                 border:1px solid rgba(255,210,62,0.85);background:rgba(255,210,62,0.18);\
                 position:relative;display:inline-flex;align-items:center;justify-content:center;cursor:pointer"
            .to_string();
    }
    if disabled {
        style.push_str(";opacity:0.55;cursor:default");
    }
    let inner = match icon {
        Some(url) => {
            let size = if badge.is_some() || count.is_some() { 24 } else { 28 };
            format!(
                "<img src=\"{}\" alt=\"\" width=\"{}\" height=\"{}\" style=\"image-rendering:pixelated\" />",
                esc(&url),
                size,
                size
            )
        }
        None => "<span style=\"display:inline-block;width:18px;height:18px;border:1px dashed rgba(255,255,255,0.3);border-radius:4px\"></span>".to_string(),
    };
    let badge_html = match badge {
        Some(b) => format!(
            "<span style=\"position:absolute;left:0;right:0;bottom:2px;text-align:center;font-size:10px;font-weight:700;color:#fff;text-shadow:0 1px 2px rgba(0,0,0,0.8)\">{}</span>",
            esc(b)
        ),
        None => match count {
            Some(c) if c > 1 => format!(
                "<span style=\"position:absolute;right:3px;bottom:2px;font-size:10px;font-weight:700;color:#fff;text-shadow:0 1px 2px rgba(0,0,0,0.8)\">{}</span>",
                c
            ),
            _ => String::new(),
        },
    };
    format!(
        "<button type=\"button\" data-wb-act=\"{}\" data-wb-arg=\"{}\" aria-label=\"{}\" style=\"{}\"{}>{}{}</button>",
        esc(act),
        esc(act_arg),
        esc(name),
        style,
        if disabled { " disabled" } else { "" },
        inner,
        badge_html
    )
}

/// ItemAnnotation 相当（名前＋説明の注釈枠）。
pub fn annotation_html(item_id: &str) -> String {
    let Some(def) = item_by_id(item_id) else {
        return String::new();
    };
    let icon = def
        .icon()
        .map(|url| {
            format!(
                "<img src=\"{}\" alt=\"\" width=\"24\" height=\"24\" style=\"image-rendering:pixelated\" />",
                esc(&url)
            )
        })
        .unwrap_or_default();
    format!(
        "<div style=\"margin-top:10px;padding:9px 10px;border-radius:10px;border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04)\">\
         <div style=\"display:flex;gap:8px;align-items:center\">{}<strong>{}</strong><span style=\"opacity:0.7;font-size:12px\">{}</span></div></div>",
        icon,
        esc(def.name),
        esc(def.desc)
    )
}

pub fn grid_open() -> &'static str {
    "<div style=\"display:flex;flex-wrap:wrap;gap:8px\">"
}

// ---------------------------------------------------------------------------
// エラー文言表
// ---------------------------------------------------------------------------

/// WorldBoxClient の TILE_ERROR_LABEL 全文。
pub fn tile_error_label(code: &str) -> Option<&'static str> {
    Some(match code {
        "tool_required" => "道具が必要",
        "tile_blocked" => "そこではできない",
        "not_owner" => "他人のもの",
        "not_ready" => "まだ育っていない",
        "no_crop" => "作物がない",
        "unknown_seed" => "種が不正",
        "unknown_block" => "ブロックが不正",
        "no_block" => "ブロックがない",
        "on_capital" => "首都には置けない",
        "not_enough_items" => "足りない",
        "fortify_max" => "要塞化は上限です",
        "insufficient_coins" => "コインが足りない",
        "fee_failed" => "支払いに失敗した",
        "fee_pending" => "支払いを確認中",
        "economy_unavailable" => "いま支払いができない",
        "world_frozen" => "いまは変更できない（凍結中）",
        "too_far" => "遠すぎる",
        "depleted" => "もう無い",
        "needs_pickaxe" => "ツルハシが必要",
        "needs_golden_key" => "金の鍵が必要",
        "pickaxe_tier" => "ツルハシが弱い",
        "not_at_onsen" => "温泉が遠い",
        "unauthorized" => "ログインが必要",
        "tiles_unavailable" => "いま使えない",
        "not_empty" => "中身が入っている",
        "no_container" => "収納がない",
        "containers_unavailable" => "いま使えない",
        "already_listed" => "すでに出品されています",
        "not_listed" => "出品されていません",
        "own_stall" => "自分の屋台です",
        "insufficient_balance" => "コインが足りない",
        "not_enough_balance" => "コインが足りない",
        "no_stall" => "屋台がない",
        "stalls_unavailable" => "いま使えない",
        "stalls_failed" => "失敗しました",
        "economy_failed" => "支払いに失敗した",
        "store_failed" => "保存に失敗した",
        "invalid_coord" => "座標が不正",
        "not_allowed" => "権限がありません",
        "invalid_access" => "公開範囲が不正",
        _ => return None,
    })
}

pub fn tile_error_or(code: &str, fallback: &str) -> String {
    tile_error_label(code)
        .map(|s| s.to_string())
        .unwrap_or_else(|| fallback.to_string())
}

/// WorldBoxClient の NATION_ERROR_LABEL 全文。
pub fn nation_error_label(code: &str) -> String {
    match code {
        "already_in_nation" => "既に国に所属しています",
        "nation_exists" => "そのサーバーの国は既にあります",
        "no_free_tile" => "首都を置ける空き地がありません",
        "not_owner" => "建国はサーバーのオーナーのみです",
        "not_member" => "そのサーバーのメンバーではありません",
        "guilds_scope_required" => "サーバー情報の取得に再ログインが必要です",
        "guilds_unavailable" => "サーバー情報を取得できませんでした",
        "nation_not_found" => "国が見つかりません",
        "nation_private" => "非公開の国です",
        "not_in_nation" => "国に所属していません",
        "king_must_transfer_or_disband" => "国民がいる間、王は離脱できません",
        "not_at_guild_board" => "ギルドボードの前で操作してください",
        "insufficient_coins" => "コインが足りません",
        "fee_failed" => "手数料の支払いに失敗しました",
        "fee_pending" => "手数料の支払いを確認中です",
        "economy_unavailable" => "いま支払いができません",
        "unauthorized" => "ログインが必要です",
        "forbidden" => "その権限がありません",
        _ => "失敗しました",
    }
    .to_string()
}

/// アイテム名のカンマ区切り要約（postSurfaceObject/postCatch の gained 表示）。
pub fn gained_names(gained: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(obj) = gained.as_object() {
        for (id, n) in obj {
            let name = item_by_id(id).map(|d| d.name).unwrap_or(id.as_str());
            let c = n.as_i64().unwrap_or(0);
            if c > 1 {
                parts.push(format!("{name}×{c}"));
            } else {
                parts.push(name.to_string());
            }
        }
    }
    parts.join("、")
}

/// 所持アイテム一覧（ITEMS 順、count>0）。
pub fn owned_items(items: &HashMap<String, i64>) -> Vec<(&'static str, i64)> {
    ITEMS
        .iter()
        .filter_map(|d| {
            let c = items.get(d.id).copied().unwrap_or(0);
            if c > 0 {
                Some((d.id, c))
            } else {
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// カジノ（WorldBoxCasinoPanel.tsx）
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum LoadState {
    Loading,
    Guest,
    Unavailable,
    Ready,
}

#[derive(Clone)]
pub struct Celebration {
    pub tier: i32,
    pub amount: i64,
    pub started_ms: f64,
    pub seed: u64,
}

pub struct CasinoState {
    pub load: LoadState,
    pub data: Option<Value>,
    pub bet: i64,
    pub pick: String,
    pub dice_range: i64,
    pub dice_number: String,
    pub busy: bool,
    pub msg: Option<String>,
    pub tournament: Option<Value>,
    pub tournament_msg: Option<String>,
    pub bj_final: Option<Value>,
    pub last_go: Option<Value>,
    pub reels: [i64; 3],
    pub stopped: usize,
    pub reach: bool,
    pub spinning: bool,
    pub spin_started_ms: f64,
    pub wheel_num: Option<i64>,
    pub wheel_color: Option<String>,
    pub dice_face: Option<i64>,
    pub rolling7: Option<Vec<Option<i64>>>,
    pub last_spin: Option<Value>,
    pub celebration: Option<Celebration>,
}

impl Default for CasinoState {
    fn default() -> Self {
        CasinoState {
            load: LoadState::Loading,
            data: None,
            bet: 100,
            pick: "red".to_string(),
            dice_range: 6,
            dice_number: String::new(),
            busy: false,
            msg: None,
            tournament: None,
            tournament_msg: None,
            bj_final: None,
            last_go: None,
            reels: [0, 1, 2],
            stopped: 3,
            reach: false,
            spinning: false,
            spin_started_ms: 0.0,
            wheel_num: None,
            wheel_color: None,
            dice_face: None,
            rolling7: None,
            last_spin: None,
            celebration: None,
        }
    }
}

pub const CASINO_BET_TIERS: [i64; 3] = [10, 100, 1000];
pub const SLOT_SYMBOLS: [(&str, &str); 6] = [
    ("7", "#ffd23e"),
    ("◆", "#7ad0ff"),
    ("★", "#ffb3e2"),
    ("●", "#9dff70"),
    ("▲", "#ffa25e"),
    ("■", "#c9c9d6"),
];
pub const DICE_RANGES: [i64; 3] = [6, 20, 100];

pub fn casino_machine_label(m: &str) -> &str {
    match m {
        "slot" => "スロット",
        "slot7" => "セブンスロット",
        "roulette" => "ルーレット",
        "dice" => "ダイス",
        "blackjack" => "ブラックジャック",
        "double" => "ダブルアップ",
        _ => "",
    }
}

pub fn casino_error_label(code: &str, is_play: bool) -> String {
    match code {
        "not_enough_coins" => "コインが足りません",
        "not_at_casino" => "カジノの機器の前にいません",
        "wrong_machine" => "その機器では遊べません",
        "invalid_bet" => "ベット額が不正です",
        "invalid_dice_range" => "範囲が不正です",
        "invalid_dice_number" => "予想が不正です",
        "session_active" => "進行中のゲームがあります",
        "no_session" => "ゲームが始まっていません",
        "bet_pending" => "前のベットを精算中です。少し待ってください",
        "bet_failed" => "ベットが失敗しました",
        "unauthorized" => "ログインが必要です",
        "discord_required" => "Discord ログインが必要です",
        "economy_unavailable" => "いまカジノを使えません",
        "economy_failed" => "受け付けられませんでした",
        "tournament_closed" => "大会は締め切られました",
        "tournament_full" => "大会は満員です",
        _ => {
            if is_play {
                "遊べませんでした"
            } else {
                "受け付けられませんでした"
            }
        }
    }
    .to_string()
}

pub fn casino_op_status_label(s: &str) -> &str {
    match s {
        "pending" => "処理中",
        "done" => "精算済み",
        "failed" => "失敗",
        _ => s,
    }
}

pub fn casino_reason_label(r: &str) -> &str {
    match r {
        "casino_slot" => "スロット",
        "casino_roulette" => "ルーレット",
        "casino_dice" => "ダイス",
        "casino_slot7" => "セブン",
        "casino_blackjack" => "BJ",
        "casino_double" => "ダブル",
        _ => r,
    }
}

pub fn bj_outcome_label(o: &str) -> &str {
    match o {
        "blackjack" => "ブラックジャック",
        "dealer_blackjack" => "ディーラーのブラックジャック",
        "win" => "勝ち",
        "lose" => "負け",
        "push" => "引き分け",
        "bust" => "バースト",
        _ => o,
    }
}

pub fn suit_glyph(suit: &str) -> (&str, &str) {
    match suit {
        "spade" => ("♠", "#e8e8f0"),
        "heart" => ("♥", "#ff7a7a"),
        "diamond" => ("♦", "#ff7a7a"),
        "club" => ("♣", "#e8e8f0"),
        _ => ("?", "#e8e8f0"),
    }
}

pub fn rank_label(rank: i64) -> String {
    match rank {
        1 => "A".to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        n => n.to_string(),
    }
}

/// ブラックジャックの手合計（A は 11、21 超で -10 調整）。
pub fn hand_total(hand: &[Value]) -> i64 {
    let mut total = 0i64;
    let mut aces = 0i64;
    for c in hand {
        let r = ji(c, "rank");
        if r == 1 {
            total += 11;
            aces += 1;
        } else {
            total += r.min(10);
        }
    }
    while total > 21 && aces > 0 {
        total -= 10;
        aces -= 1;
    }
    total
}

/// casino-fx.ts: 配当倍率から演出ティア（0〜4）。
pub fn win_tier(payout: i64, bet: i64) -> i32 {
    if payout <= 0 || bet <= 0 {
        return 0;
    }
    let ratio = payout as f64 / bet as f64;
    if ratio >= 50.0 {
        4
    } else if ratio >= 10.0 {
        3
    } else if ratio >= 2.0 {
        2
    } else {
        1
    }
}

pub fn tier_fx(tier: i32) -> (usize, f64, bool, bool) {
    match tier {
        1 => (24, 500.0, false, false),
        2 => (60, 900.0, true, false),
        3 => (130, 1500.0, true, true),
        4 => (240, 2400.0, true, true),
        _ => (0, 0.0, false, false),
    }
}

pub fn count_up_value(amount: i64, started_ms: f64, dur_ms: f64, now_ms: f64) -> i64 {
    if dur_ms <= 0.0 {
        return amount;
    }
    let t = ((now_ms - started_ms) / dur_ms).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    (amount as f64 * e).round() as i64
}

pub fn is_reach(reels: &[i64; 3]) -> bool {
    reels[0] == reels[1]
}

const CONFETTI_COLORS: [&str; 5] = ["#ffd23e", "#ff7a7a", "#7ac7ff", "#9dff70", "#e8e8f0"];

/// 決定的な紙吹雪粒子（seed からの LCG、casino-fx.ts の confettiParticles 相当）。
pub struct Confetti {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub size: f64,
    pub color: &'static str,
    pub delay: f64,
    pub spin: f64,
}

fn lcg_next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) & ((1u64 << 53) - 1)) as f64 / (1u64 << 53) as f64
}

pub fn confetti_particles(count: usize, seed: u64) -> Vec<Confetti> {
    let mut st = seed ^ 0x9E3779B97F4A7C15;
    (0..count)
        .map(|i| Confetti {
            x: 0.5 + (lcg_next(&mut st) - 0.5) * 0.5,
            y: 0.28 + (lcg_next(&mut st) - 0.5) * 0.08,
            vx: (lcg_next(&mut st) - 0.5) * 1.6,
            vy: -(0.9 + lcg_next(&mut st) * 1.1),
            size: 4.0 + lcg_next(&mut st) * 6.0,
            color: CONFETTI_COLORS[i % CONFETTI_COLORS.len()],
            delay: lcg_next(&mut st) * 0.25,
            spin: (lcg_next(&mut st) - 0.5) * 12.0,
        })
        .collect()
}

pub const CASINO_JUICE_CSS: &str = "@keyframes wb-casino-pop{0%{transform:scale(0.6);opacity:0}60%{transform:scale(1.12);opacity:1}100%{transform:scale(1);opacity:1}}\
@keyframes wb-casino-shake{0%,100%{transform:translateX(0)}20%{transform:translateX(-5px)}40%{transform:translateX(5px)}60%{transform:translateX(-3px)}80%{transform:translateX(3px)}}\
@keyframes wb-casino-flash{0%{opacity:0.55}100%{opacity:0}}\
@keyframes wb-casino-reach{0%,100%{box-shadow:0 0 0 rgba(255,80,80,0)}50%{box-shadow:0 0 18px rgba(255,80,80,0.55)}}\
@keyframes wb-casino-gold{0%,100%{box-shadow:0 0 6px rgba(255,210,62,0.35)}50%{box-shadow:0 0 20px rgba(255,210,62,0.8)}}\
@keyframes wb-casino-deal{0%{transform:translateY(-8px);opacity:0}100%{transform:translateY(0);opacity:1}}\
@keyframes wb-casino-bounce{0%{transform:scale(1)}40%{transform:scale(1.18)}100%{transform:scale(1)}}";

const CASINO_BTN: &str = "min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:14px;cursor:pointer";
const CASINO_CHIP_ON: &str = "min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid rgba(255,210,62,0.8);background:rgba(255,210,62,0.22);color:#fff;font-size:14px;cursor:pointer";

fn casino_bet_row(st: &CasinoState, action_html: &str) -> String {
    let mut chips = String::new();
    for t in CASINO_BET_TIERS {
        chips.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"casino-bet\" data-wb-arg=\"{}\" aria-pressed=\"{}\" style=\"{}\">{}</button>",
            t,
            st.bet == t,
            if st.bet == t { CASINO_CHIP_ON } else { CASINO_BTN },
            t
        ));
    }
    format!(
        "<div style=\"display:flex;gap:8px;align-items:center;margin-top:14px;flex-wrap:wrap\"><span style=\"font-size:13px;opacity:0.85\">ベット</span>{}<span style=\"flex:1\"></span>{}</div>",
        chips, action_html
    )
}

fn casino_start_btn(label: &str, act: &str, disabled: bool) -> String {
    format!(
        "<button type=\"button\" data-wb-act=\"{}\" style=\"min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid rgba(255,210,62,0.7);background:rgba(255,210,62,0.25);color:#fff;font-size:14px;font-weight:700;cursor:pointer\"{}>{}</button>",
        act,
        if disabled { " disabled" } else { "" },
        esc(label)
    )
}

fn card_box(card: &Value, hidden: bool) -> String {
    if hidden {
        return "<span style=\"display:inline-flex;width:40px;height:54px;border-radius:6px;font-size:17px;font-weight:700;background:rgba(255,255,255,0.1);align-items:center;justify-content:center;animation:wb-casino-deal 0.28s\">?</span>".to_string();
    }
    let suit = jstr(card, "suit");
    let (glyph, color) = suit_glyph(&suit);
    format!(
        "<span style=\"display:inline-flex;width:40px;height:54px;border-radius:6px;font-size:17px;font-weight:700;background:rgba(255,255,255,0.1);color:{};align-items:center;justify-content:center;animation:wb-casino-deal 0.28s\">{}{}</span>",
        color,
        esc(&rank_label(ji(card, "rank"))),
        glyph
    )
}

/// カジノパネル全体の HTML（オーバーレイ内 body に入れる）。
pub fn casino_html(st: &CasinoState, now_ms: f64) -> String {
    let mut h = format!("<style>{}</style>", CASINO_JUICE_CSS);
    let data = st.data.as_ref();
    let machine = data.map(|d| jstr(d, "machine")).unwrap_or_default();
    let machine_label = if machine.is_empty() || machine == "null" {
        ""
    } else {
        casino_machine_label(&machine)
    };
    let balance = data.map(|d| ji(d, "effectiveBalance"));
    // ヘッダー（sticky）。
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-14px;margin:-14px -14px 0;padding:14px 14px 8px;background:rgba(12,10,18,0.98);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:15px\">カジノ</strong>{}\
         <span style=\"flex:1\"></span>{}\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
        if machine_label.is_empty() {
            String::new()
        } else {
            format!("<span style=\"color:#ffd23e;font-weight:700\">{}</span>", machine_label)
        },
        match balance {
            Some(b) => format!("<span style=\"font-size:13px\">残高 {}</span>", fmt_num(b)),
            None => String::new(),
        }
    ));
    match st.load {
        LoadState::Loading => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85\">読み込み中…</p>");
            return h;
        }
        LoadState::Guest => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85\">ログインが必要です</p>");
            return h;
        }
        LoadState::Unavailable => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85\">いまカジノを使えません</p>");
            return h;
        }
        LoadState::Ready => {}
    }
    let Some(data) = data else { return h };
    let session = data.get("session").filter(|s| !s.is_null()).cloned();
    let user_state = data.get("userState").cloned().unwrap_or(Value::Null);
    let kakuhen = ji(&user_state, "kakuhen");
    let internal_mode = jstr(&user_state, "internalMode");
    let eff_balance = ji(data, "effectiveBalance");
    let start_disabled = st.busy || st.bet > eff_balance;

    let sess_kind = session
        .as_ref()
        .map(|s| jstr(s, "kind"))
        .unwrap_or_default();
    let show_slot7 = machine == "slot7" || sess_kind == "slot7";
    let show_bj = machine == "blackjack" || sess_kind == "blackjack";
    let show_double = machine == "double" || sess_kind == "double";

    if (machine.is_empty() || machine == "null") && !show_slot7 && !show_bj && !show_double {
        h.push_str("<p style=\"font-size:14px;opacity:0.85;margin-top:12px\">遊びたいゲームの台・テーブルの前へ</p>");
    }

    // --- スロット ---
    if machine == "slot" {
        let mut reels = String::new();
        for i in 0..3 {
            let (glyph, color) = SLOT_SYMBOLS[st.reels[i].clamp(0, 5) as usize];
            let stopped = !st.spinning || st.stopped > i;
            let reach_style = if st.reach && i == 2 && st.spinning {
                "border:1px solid #ff5050;box-shadow:0 0 18px rgba(255,80,80,0.55);"
            } else {
                ""
            };
            reels.push_str(&format!(
                "<span style=\"display:inline-flex;width:72px;height:84px;border-radius:10px;font-size:44px;font-weight:700;background:rgba(255,255,255,0.08);color:{};align-items:center;justify-content:center;{}{}\">{}</span>",
                color,
                reach_style,
                if stopped && !st.spinning { "animation:wb-casino-bounce 0.3s;" } else { "" },
                glyph
            ));
        }
        h.push_str(&format!(
            "<div style=\"display:flex;gap:8px;justify-content:center;margin-top:14px\">{}</div>",
            reels
        ));
        if st.reach && st.spinning {
            h.push_str("<p style=\"text-align:center;color:#ff5050;font-size:18px;font-weight:800;margin:8px 0 0\">リーチ</p>");
        }
        h.push_str(&casino_bet_row(
            st,
            &casino_start_btn("回す", "casino-play-slot", start_disabled || st.spinning),
        ));
    }

    // --- ルーレット ---
    if machine == "roulette" {
        let (bg, label) = match &st.wheel_num {
            Some(n) => {
                let c = st.wheel_color.as_deref().unwrap_or("");
                let bg = if c == "red" {
                    "#b03030"
                } else if c == "green" {
                    "#2e7d46"
                } else {
                    "#26262e"
                };
                (bg, n.to_string())
            }
            None => ("#26262e", "?".to_string()),
        };
        h.push_str(&format!(
            "<div style=\"display:flex;flex-direction:column;align-items:center;gap:10px;margin-top:14px\">\
             <span style=\"display:inline-flex;width:84px;height:84px;border-radius:50%;font-size:34px;font-weight:700;background:{};border:2px solid rgba(255,255,255,0.35);align-items:center;justify-content:center;{}\">{}</span>\
             <div style=\"display:flex;gap:8px\">\
             <button type=\"button\" data-wb-act=\"casino-pick\" data-wb-arg=\"red\" style=\"{}\">赤</button>\
             <button type=\"button\" data-wb-act=\"casino-pick\" data-wb-arg=\"black\" style=\"{}\">黒</button></div></div>",
            bg,
            if st.wheel_num.is_some() { "animation:wb-casino-bounce 0.35s;" } else { "" },
            label,
            if st.pick == "red" {
                "min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid #ff8a8a;background:#b03030;color:#fff;cursor:pointer"
            } else {
                CASINO_BTN
            },
            if st.pick == "black" {
                "min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid #9a9aad;background:#26262e;color:#fff;cursor:pointer"
            } else {
                CASINO_BTN
            }
        ));
        h.push_str(&casino_bet_row(
            st,
            &casino_start_btn(
                "回す",
                "casino-play-roulette",
                start_disabled || st.spinning,
            ),
        ));
    }

    // --- ダイス ---
    if machine == "dice" {
        let mut ranges = String::new();
        for r in DICE_RANGES {
            ranges.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"casino-dice-range\" data-wb-arg=\"{}\" style=\"{}\">1〜{}</button>",
                r,
                if st.dice_range == r { CASINO_CHIP_ON } else { CASINO_BTN },
                r
            ));
        }
        h.push_str(&format!(
            "<div style=\"display:flex;flex-direction:column;align-items:center;gap:10px;margin-top:14px\">\
             <span style=\"display:inline-flex;width:84px;height:84px;border-radius:14px;font-size:34px;font-weight:700;background:rgba(255,255,255,0.08);align-items:center;justify-content:center\">{}</span>\
             <div style=\"display:flex;gap:8px\">{}</div>\
             <label style=\"font-size:13px\">予想 <input data-wb-casino-dice-number type=\"number\" value=\"{}\" style=\"width:76px;min-height:34px;padding:4px 8px;border-radius:8px\" /></label></div>",
            st.dice_face.map(|d| d.to_string()).unwrap_or_else(|| "?".to_string()),
            ranges,
            esc(&st.dice_number)
        ));
        h.push_str(&casino_bet_row(
            st,
            &casino_start_btn("振る", "casino-play-dice", start_disabled || st.spinning),
        ));
    }

    // スロット/ルーレット/ダイス共通の結果表示。
    if (machine == "slot" || machine == "roulette" || machine == "dice")
        && !st.spinning
        && st.celebration.is_none()
    {
        if let Some(res) = data.get("lastResult") {
            let payout = ji(res, "payout");
            if payout > 0 {
                h.push_str(&format!(
                    "<p style=\"text-align:center;font-weight:700;margin:10px 0 0\">当たり 配当 {}</p>",
                    fmt_num(payout)
                ));
            }
        }
    }

    // --- セブンスロット ---
    if show_slot7 {
        match &session {
            None => {
                let mut boxes = String::new();
                for _ in 0..7 {
                    boxes.push_str("<span style=\"flex:1;height:56px;border-radius:8px;font-size:30px;font-weight:700;background:rgba(255,255,255,0.08);color:#ffd23e;display:inline-flex;align-items:center;justify-content:center\">7</span>");
                }
                h.push_str(&format!(
                    "<div style=\"display:flex;gap:4px;margin-top:14px\">{}</div>",
                    boxes
                ));
                h.push_str(&casino_bet_row(
                    st,
                    &casino_start_btn("始める", "casino-slot7-start", start_disabled),
                ));
                h.push_str(&format!(
                    "<p style=\"font-size:12px;opacity:0.8;margin:8px 0 0\">先払い {} コイン</p>",
                    fmt_num(st.bet)
                ));
            }
            Some(sess) => {
                let digits: Vec<Option<i64>> = match &st.rolling7 {
                    Some(r) => r.clone(),
                    None => jarr(sess, "lastReels")
                        .iter()
                        .map(|v| v.as_i64())
                        .chain(std::iter::repeat(None))
                        .take(7)
                        .collect(),
                };
                let mut boxes = String::new();
                for d in &digits {
                    let (txt, color) = match d {
                        Some(7) => ("7".to_string(), "#ffd23e"),
                        Some(6) => ("6".to_string(), "#ff7a7a"),
                        Some(n) => (n.to_string(), "#fff"),
                        None => ("―".to_string(), "#fff"),
                    };
                    boxes.push_str(&format!(
                        "<span style=\"flex:1;height:56px;border-radius:8px;font-size:30px;font-weight:700;background:rgba(255,255,255,0.08);color:{};display:inline-flex;align-items:center;justify-content:center\">{}</span>",
                        color, txt
                    ));
                }
                h.push_str(&format!(
                    "<div style=\"display:flex;gap:4px;padding:4px;border-radius:10px;margin-top:14px;{}\">{}</div>",
                    if kakuhen > 0 { "animation:wb-casino-gold 1.1s infinite;" } else { "" },
                    boxes
                ));
                let remaining = ji(sess, "remaining");
                let total = ji(sess, "total");
                let pending_reward = ji(sess, "pendingReward");
                let pending_penalty = ji(sess, "pendingPenalty");
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:10px 0 0\">残り {} / {}　払い戻し集計 {}{}{}</p>",
                    remaining,
                    total,
                    fmt_num(pending_reward),
                    if pending_penalty > 0 {
                        format!("　<span style=\"color:#ff7a7a\">ペナルティ {}</span>", fmt_num(pending_penalty))
                    } else {
                        String::new()
                    },
                    if kakuhen > 0 {
                        format!("　<span style=\"color:#ffd23e\">確変 {}</span>", kakuhen)
                    } else {
                        String::new()
                    }
                ));
                if st.celebration.is_none() {
                    if let Some(ls) = &st.last_spin {
                        let ev = jstr(ls, "type");
                        let reward = ji(ls, "reward");
                        let penalty = ji(ls, "penalty");
                        let label = if ev == "super_jackpot" {
                            "超JACKPOT".to_string()
                        } else if ev == "six_confiscate" {
                            "66666".to_string()
                        } else if penalty > 0 {
                            format!("ペナルティ -{}", fmt_num(penalty))
                        } else if reward > 0 {
                            format!("+{}", fmt_num(reward))
                        } else {
                            "はずれ".to_string()
                        };
                        h.push_str(&format!(
                            "<p style=\"font-weight:700;margin:8px 0 0\">{}</p>",
                            esc(&label)
                        ));
                    }
                }
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"casino-slot7-spin\" style=\"width:100%;margin-top:10px;min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid rgba(255,210,62,0.7);background:rgba(255,210,62,0.25);color:#fff;font-size:14px;font-weight:700;cursor:pointer\"{}>回す（{}）</button>",
                    if st.busy || st.rolling7.is_some() || remaining <= 0 { " disabled" } else { "" },
                    fmt_num(ji(sess, "bet"))
                ));
            }
        }
    }

    // --- ブラックジャック ---
    if show_bj {
        let view = session.clone().or_else(|| st.bj_final.clone());
        match view {
            None => {
                h.push_str(&casino_bet_row(
                    st,
                    &casino_start_btn("配る", "casino-bj-start", start_disabled),
                ));
            }
            Some(v) => {
                let dealer = jarr(&v, "dealerHand");
                let player = jarr(&v, "playerHand");
                let hidden = jbool(&v, "dealerHidden");
                let dtotal = hand_total(dealer);
                let ptotal = hand_total(player);
                let mut dcards = String::new();
                for (i, c) in dealer.iter().enumerate() {
                    dcards.push_str(&card_box(c, hidden && i > 0));
                }
                let mut pcards = String::new();
                for c in player {
                    pcards.push_str(&card_box(c, false));
                }
                h.push_str(&format!(
                    "<p style=\"font-size:12px;opacity:0.85;margin:14px 0 4px\">ディーラー {}</p><div style=\"display:flex;gap:6px\">{}</div>\
                     <p style=\"font-size:12px;opacity:0.85;margin:10px 0 4px\">あなた {}（ベット {}）</p><div style=\"display:flex;gap:6px\">{}</div>",
                    if hidden { format!("{} +?", dtotal) } else { dtotal.to_string() },
                    dcards,
                    ptotal,
                    fmt_num(if ji(&v, "totalBet") > 0 { ji(&v, "totalBet") } else { ji(&v, "bet") }),
                    pcards
                ));
                let phase = jstr(&v, "phase");
                let outcome = jstr(&v, "outcome");
                if phase == "player" && session.is_some() {
                    let can_double = player.len() == 2 && !jbool(&v, "doubled");
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;margin-top:12px\">\
                         <button type=\"button\" data-wb-act=\"casino-bj-hit\" style=\"flex:1;{}\">ヒット</button>\
                         <button type=\"button\" data-wb-act=\"casino-bj-stand\" style=\"flex:1;{}\">スタンド</button>{}</div>",
                        CASINO_BTN,
                        CASINO_BTN,
                        if can_double {
                            format!("<button type=\"button\" data-wb-act=\"casino-bj-double\" style=\"flex:1;{}\">ダブル</button>", CASINO_BTN)
                        } else {
                            String::new()
                        }
                    ));
                } else if !outcome.is_empty() {
                    h.push_str(&format!(
                        "<p style=\"font-weight:700;margin:12px 0 0\">{}</p>",
                        bj_outcome_label(&outcome)
                    ));
                    if session.is_none() {
                        h.push_str(&casino_bet_row(
                            st,
                            &casino_start_btn("もう一度", "casino-bj-start", start_disabled),
                        ));
                    }
                }
            }
        }
    }

    // --- ダブルアップ ---
    if show_double {
        match &session {
            None => {
                h.push_str(&casino_bet_row(
                    st,
                    &casino_start_btn("始める", "casino-double-start", start_disabled),
                ));
            }
            Some(sess) => {
                let mult = jnum(sess, "multiplier").unwrap_or(1.0);
                let cur = ji(sess, "currentValue");
                let streak = ji(sess, "streak");
                let fever = internal_mode == "FEVER";
                let hot = streak >= 3 || fever;
                h.push_str(&format!(
                    "<div style=\"text-align:center;margin-top:14px\">\
                     <div style=\"font-size:30px;font-weight:700;animation:wb-casino-pop 0.3s;{}\">×{:.2}</div>\
                     <div style=\"font-size:20px;font-weight:700;{}\">{} コイン</div>\
                     <div style=\"font-size:13px;opacity:0.85\">{} 連勝{}</div></div>",
                    if hot { "color:#ffd23e;text-shadow:0 0 14px rgba(255,210,62,0.7);" } else { "" },
                    mult,
                    if hot { "color:#ffd23e;" } else { "" },
                    fmt_num(cur),
                    streak,
                    if fever { "　<span style=\"color:#ffd23e;font-weight:700\">FEVER</span>" } else { "" }
                ));
                if let Some(lg) = &st.last_go {
                    if jbool(lg, "busted") {
                        h.push_str("<p style=\"text-align:center;font-weight:700;margin:8px 0 0\">バースト</p>");
                    } else if jstr(lg, "result") == "win" || jbool(lg, "win") {
                        h.push_str("<p style=\"text-align:center;font-weight:700;margin:8px 0 0\">成功</p>");
                    }
                }
                if jbool(sess, "busted") {
                    h.push_str("<p style=\"text-align:center;font-size:12px;opacity:0.8;margin:8px 0 0\">精算中…</p>");
                } else {
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;margin-top:12px\">\
                         <button type=\"button\" data-wb-act=\"casino-double-go\" style=\"flex:1;{}\"{}>GO</button>\
                         <button type=\"button\" data-wb-act=\"casino-double-cashout\" style=\"flex:1;{}\"{}>精算する</button></div>",
                        CASINO_BTN,
                        if st.busy { " disabled" } else { "" },
                        CASINO_BTN,
                        if st.busy { " disabled" } else { "" }
                    ));
                }
            }
        }
    }

    // --- 履歴 ---
    let ops = jarr(data, "ops");
    let pending_sum: i64 = ops
        .iter()
        .filter(|o| jstr(o, "status") == "pending")
        .map(|o| ji(o, "amount"))
        .sum();
    if pending_sum > 0 {
        h.push_str(&format!(
            "<p style=\"font-size:12px;opacity:0.8;margin:12px 0 0\">処理中 {} コイン</p>",
            fmt_num(pending_sum)
        ));
    }
    for op in ops.iter().take(3) {
        let status = jstr(op, "status");
        h.push_str(&format!(
            "<div style=\"display:flex;gap:8px;border-top:1px solid rgba(255,255,255,0.12);padding:6px 0;font-size:13px;margin-top:8px\">\
             <span>{}</span><span style=\"opacity:0.75\">ベット {}</span>{}<span style=\"flex:1\"></span><span style=\"opacity:0.75\">{}</span></div>",
            casino_reason_label(&jstr(op, "reason")),
            fmt_num(ji(op, "amount")),
            if status == "done" {
                format!("<span>配当 {}</span>", fmt_num(ji(op, "appliedAmount")))
            } else {
                String::new()
            },
            casino_op_status_label(&status)
        ));
    }

    // --- 大会 ---
    if let Some(t) = &st.tournament {
        let status = jstr(t, "status");
        h.push_str("<div style=\"border-top:1px solid rgba(255,255,255,0.12);margin-top:12px;padding-top:10px\"><p style=\"font-size:14px;font-weight:700;margin:0 0 8px\">大会</p>");
        match status.as_str() {
            "entry" => {
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:0 0 8px\">募集中（{}/{}人）・賞金総額 {}</p>",
                    ji(t, "entrantCount"),
                    ji(t, "maxEntrants"),
                    fmt_num(ji(t, "prizePool"))
                ));
                if jbool(t, "entered") {
                    h.push_str("<p style=\"font-size:13px;margin:0\">参加済みです</p>");
                } else {
                    h.push_str(&format!(
                        "<button type=\"button\" data-wb-act=\"casino-tournament-enter\" style=\"width:100%;display:flex;justify-content:space-between;{}\"><span>参加する</span><span>参加費 {}</span></button>",
                        CASINO_BTN,
                        fmt_num(ji(t, "fee"))
                    ));
                }
            }
            "running" => {
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:0 0 8px\">対局中・賞金総額 {}</p>",
                    fmt_num(ji(t, "prizePool"))
                ));
                if jbool(t, "entered") {
                    h.push_str(&format!(
                        "<p style=\"font-size:13px;margin:0 0 8px\"> — あなたの純益 {}（{}位）</p>",
                        fmt_num(ji(t, "myNet")),
                        ji(t, "myRank")
                    ));
                }
                for s in jarr(t, "standings") {
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;font-size:13px;padding:3px 0\"><span>{}位</span><span>{}</span><span style=\"flex:1\"></span><span>純益 {}</span></div>",
                        ji(s, "rank"),
                        if jbool(s, "you") { "あなた" } else { "参加者" },
                        fmt_num(ji(s, "net"))
                    ));
                }
            }
            "done" => {
                let standings = jarr(t, "standings");
                let label = if ji(t, "entrantCount") < 2 {
                    "不成立 — 参加費を返金します".to_string()
                } else if standings.first().map(|s| ji(s, "net")).unwrap_or(0) > 0 {
                    "終了 — 賞金を配分しました".to_string()
                } else {
                    "終了 — 純益プラスの参加者がいませんでした".to_string()
                };
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:0\">{}</p>",
                    label
                ));
                if jbool(t, "entered") {
                    h.push_str(&format!(
                        "<p style=\"font-size:13px;margin:4px 0 0\">あなたの純益 {}（{}位）</p>",
                        fmt_num(ji(t, "myNet")),
                        ji(t, "myRank")
                    ));
                }
            }
            _ => {
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"casino-tournament-enter\" style=\"width:100%;display:flex;justify-content:space-between;{}\"{}><span>大会に参加する</span><span>参加費 {} → 純益の上位3人が賞金を分け合う</span></button>",
                    CASINO_BTN,
                    if machine.is_empty() || machine == "null" { " disabled" } else { "" },
                    fmt_num(ji(t, "fee"))
                ));
            }
        }
        h.push_str("</div>");
    }

    // 演出レイヤー（フラッシュ＋配当バナー）。紙吹雪は canvas を worldbox 側で描く。
    if let Some(c) = &st.celebration {
        let (_, count_ms, flash, shake) = tier_fx(c.tier);
        let _ = shake;
        if flash || c.tier == 0 {
            let color = if c.tier == 0 {
                "rgba(255,60,60,0.5)"
            } else {
                "rgba(255,210,62,0.55)"
            };
            h.push_str(&format!(
                "<div style=\"position:absolute;inset:0;z-index:2;pointer-events:none;background:{};animation:wb-casino-flash 0.6s forwards\"></div>",
                color
            ));
        }
        if c.tier > 0 && c.amount > 0 {
            let shown = count_up_value(c.amount, c.started_ms, count_ms, now_ms);
            h.push_str(&format!(
                "<div style=\"position:absolute;left:0;right:0;top:38%;z-index:4;text-align:center;pointer-events:none;font-weight:800;font-size:{}px;color:#ffd23e;text-shadow:0 2px 10px rgba(0,0,0,0.7);animation:wb-casino-pop 0.35s\">+{}</div>",
                if c.tier >= 3 { 30 } else { 22 },
                fmt_num(shown)
            ));
            h.push_str("<canvas data-wb-casino-confetti style=\"position:absolute;inset:0;z-index:3;pointer-events:none;width:100%;height:100%\"></canvas>");
        }
    }

    if let Some(m) = &st.tournament_msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// 経済（WorldBoxEconomyPanel.tsx）
// ---------------------------------------------------------------------------

use crate::wb_items::CROPS;
use crate::wb_profile::PlayerProfile;
use crate::wb_shops::is_shop_excluded;
use crate::wb_shops::{
    daily_price_for, daily_stock_for_genre, fmt_tokens, genre_by_id, quote_buy_tokens,
    quote_sell_aga, shop_day_key_of,
};

pub struct EconomyState {
    pub load: LoadState,
    pub tab: String,
    pub bridge: Option<Value>,
    pub sel_bag: Option<String>,
    pub sel_shop: Option<String>,
    pub sel_sell: Option<String>,
    pub sel_discovered: Option<String>,
    pub sel_enhance: Option<String>,
    pub craft_set: Vec<(String, i64)>,
    pub craft_busy: bool,
    pub craft_started_ms: f64,
    pub craft_hint: Option<String>,
    pub crafted: Option<(String, Option<String>)>,
    pub steal_targets: Vec<(String, String)>,
    pub token: Option<Value>,
    pub msg: Option<String>,
    pub enhance_flash: Option<(String, f64)>,
    pub tab_forced: bool,
}

impl Default for EconomyState {
    fn default() -> Self {
        EconomyState {
            load: LoadState::Loading,
            tab: "bag".to_string(),
            bridge: None,
            sel_bag: None,
            sel_shop: None,
            sel_sell: None,
            sel_discovered: None,
            sel_enhance: None,
            craft_set: Vec::new(),
            craft_busy: false,
            craft_started_ms: 0.0,
            craft_hint: None,
            crafted: None,
            steal_targets: Vec::new(),
            token: None,
            msg: None,
            enhance_flash: None,
            tab_forced: false,
        }
    }
}

pub struct EconomyCtx {
    pub space: String,
    pub station: Option<String>,
    pub genre: Option<String>,
    pub world_kinds: Vec<String>,
}

pub fn economy_error_label(code: &str) -> String {
    match code {
        "not_enough_coins" => "コインが足りません",
        "not_enough_items" => "アイテムが足りません",
        "hunger_full" => "もう満腹です",
        "work_disabled" => "労働は廃止されました",
        "steal_cooldown" => "steal はクールダウン中です",
        "target_protected" => "その相手からは盗めません",
        "target_recently_stolen" => "その相手は最近盗まれたばかりで保護されています",
        "self_target" => "自分からは盗めません",
        "unauthorized" => "ログインが必要です",
        "discord_required" => "コインの移動には Discord ログインが必要です",
        "economy_unavailable" => "いま経済ブリッジを使えません",
        "economy_failed" => "コインの移動を受け付けられませんでした",
        "invalid_recipient" => "相手のIDが不正です",
        "self_transfer" => "自分には送れません",
        "invalid_amount" => "金額が不正です",
        "not_at_shop" => "ショップの前にいません",
        "wrong_shop" => "この店では買えません",
        "not_sold" => "販売していません",
        "not_at_workbench" => "作業台の前にいません",
        "not_at_bank" => "銀行の前にいません",
        "not_at_exchange" => "取引所の前にいません",
        "trade_pending" => "取引を確認中です。少し待って残高を見てください",
        "not_sellable" => "取引所でのみ売れます",
        "position_unknown" => "位置が分かりません",
        _ => "できませんでした",
    }
    .to_string()
}

pub fn economy_action_se(action: &str) -> Option<&'static str> {
    Some(match action {
        "buy" => "buy",
        "sell" => "sell",
        "craft" => "craft",
        "eat" => "harvest",
        "enhance" => "success",
        "steal" | "token_buy" | "token_sell" | "token_convert" => "coin",
        _ => return None,
    })
}

pub fn op_kind_label(k: &str) -> &str {
    match k {
        "spend" => "支払い",
        "earn" => "受取",
        "transfer" => "送金",
        "steal" => "steal",
        "gamble" => "カジノ",
        _ => k,
    }
}

pub fn op_status_label(s: &str) -> &str {
    match s {
        "pending" => "処理中",
        "done" => "完了",
        "failed" => "失敗",
        _ => s,
    }
}

const ECO_BTN: &str = "min-height:36px;padding:4px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.06);color:#fff;font-size:14px;cursor:pointer";
const ECO_TAB_ON: &str = "min-height:36px;padding:4px 12px;border-radius:10px;border:1px solid rgba(255,210,62,0.55);background:rgba(255,210,62,0.18);color:#fff;font-size:14px;cursor:pointer";
const ECO_MUTED: &str = "opacity:0.65;font-size:13px";

fn effect_line(def: &crate::wb_items::ItemDef, shop_style: bool) -> String {
    let hunger = def.hunger.unwrap_or(0);
    let heal = def.heal.unwrap_or(0);
    let mut parts = Vec::new();
    if hunger > 0 {
        parts.push(format!(
            "{} +{}",
            if shop_style { "空腹度" } else { "空腹" },
            hunger
        ));
    }
    if heal > 0 {
        parts.push(format!("HP+{}", heal));
    }
    if def.cure_poison.unwrap_or(false) {
        parts.push("解毒".to_string());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(
            "<span style=\"opacity:0.75;font-size:12px\">{}</span>",
            parts.join("／")
        )
    }
}

/// 合成ミックス色（素材 id の hue の個数重み円平均）。
pub fn craft_mix_colors(set: &[(String, i64)], hint: Option<&str>) -> (String, String) {
    if set.is_empty() {
        return (
            "rgba(120,130,150,0.5)".to_string(),
            "rgba(160,165,175,0.35)".to_string(),
        );
    }
    let (mut sx, mut sy, mut total) = (0.0f64, 0.0f64, 0.0f64);
    for (id, count) in set {
        let mut h: i64 = 0;
        for c in id.bytes() {
            h = (h * 31 + c as i64) % 360;
        }
        let rad = (h as f64).to_radians();
        sx += rad.cos() * *count as f64;
        sy += rad.sin() * *count as f64;
        total += *count as f64;
    }
    let hue = if total > 0.0 {
        let mut deg = (sy / total).atan2(sx / total).to_degrees();
        if deg < 0.0 {
            deg += 360.0;
        }
        deg
    } else {
        0.0
    };
    let smoke = match hint {
        Some("exact") => "rgba(255,210,62,0.8)".to_string(),
        Some("near") => "rgba(255,150,80,0.65)".to_string(),
        Some("far") => "rgba(125,125,130,0.6)".to_string(),
        _ => format!("hsla({:.0},45%,65%,0.45)", hue),
    };
    (format!("hsla({:.0},65%,50%,0.85)", hue), smoke)
}

pub fn economy_html(
    st: &EconomyState,
    ctx: &EconomyCtx,
    profile: Option<&PlayerProfile>,
    now_ms: f64,
) -> String {
    let mut h = String::new();
    let balance = st.bridge.as_ref().map(|b| ji(b, "balance"));
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-12px;margin:-12px -12px 0;padding:12px 12px 8px;background:rgba(10,12,18,0.98);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong>経済</strong><span style=\"font-size:13px\">残高 {} コイン</span><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        balance.map(fmt_num).unwrap_or_else(|| "—".to_string()),
        ECO_BTN
    ));
    match st.load {
        LoadState::Loading => {
            h.push_str("<p style=\"opacity:0.75;font-size:13px\">読み込み中…</p>");
            return h;
        }
        LoadState::Guest => {
            h.push_str("<p style=\"opacity:0.75;font-size:13px\">経済機能（かばん・ショップ・合成）を使うにはログインが必要です。</p>");
            return h;
        }
        LoadState::Unavailable => {
            h.push_str("<p style=\"opacity:0.75;font-size:13px\">いまは経済機能を使えません。</p>");
            return h;
        }
        LoadState::Ready => {}
    }
    let Some(profile) = profile else { return h };

    let in_lobby = ctx.space == "lobby";
    let station = ctx.station.as_deref().unwrap_or("");
    let shop_genre: Option<String> = if station == "smith" {
        Some("smith".to_string())
    } else {
        ctx.genre.clone()
    };
    let at_shop = in_lobby && (station == "shop" || station == "smith");
    let at_sell_shop = in_lobby && station == "sell";
    let at_lobby_smith = ctx.space != "world" && station == "smith";
    let can_work = |kind: &str| at_lobby_smith || ctx.world_kinds.iter().any(|k| k == kind);
    let at_workbench = at_lobby_smith || !ctx.world_kinds.is_empty();
    let at_bank = in_lobby && station == "bank";
    let at_exchange = in_lobby && station == "exchange";

    let day_key = shop_day_key_of(now_ms as i64);
    let shop_items: Vec<(&'static str, i64)> = match &shop_genre {
        Some(g) => daily_stock_for_genre(g, &day_key)
            .into_iter()
            .map(|d| (d.id, daily_price_for(d, &day_key)))
            .collect(),
        None => ITEMS
            .iter()
            .filter(|d| !is_shop_excluded(d))
            .map(|d| (d.id, d.price))
            .collect(),
    };
    let tab_allowed = |tab: &str| -> bool {
        match tab {
            "shop" => at_shop && !shop_items.is_empty(),
            "sell" => at_sell_shop,
            "craft" => at_workbench,
            "bank" => at_bank,
            "exchange" => at_exchange,
            _ => true,
        }
    };
    let tab = if tab_allowed(&st.tab) {
        st.tab.as_str()
    } else {
        "bag"
    };

    // タブ行。
    let mut tabs = String::new();
    let tab_btn = |name: &str, label: &str, tabs: &mut String| {
        tabs.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"eco-tab\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
            name,
            if tab == name { ECO_TAB_ON } else { ECO_BTN },
            label
        ));
    };
    tab_btn("bag", "かばん", &mut tabs);
    if tab_allowed("shop") {
        let label = shop_genre
            .as_ref()
            .and_then(|g| genre_by_id(g))
            .map(|g| g.name)
            .unwrap_or("ショップ");
        tab_btn("shop", label, &mut tabs);
    }
    if tab_allowed("sell") {
        tab_btn("sell", "売却", &mut tabs);
    }
    if tab_allowed("craft") {
        tab_btn("craft", "合成", &mut tabs);
    }
    tab_btn("steal", "steal", &mut tabs);
    if tab_allowed("exchange") {
        tab_btn("exchange", "取引所", &mut tabs);
    }
    if tab_allowed("bank") {
        tab_btn("bank", "銀行", &mut tabs);
    }
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;flex-wrap:wrap;margin-top:12px\">{}</div>",
        tabs
    ));

    match tab {
        "bag" => {
            let owned = owned_items(&profile.items);
            if owned.is_empty() {
                h.push_str(&format!("<p style=\"{}\">かばんは空です</p>", ECO_MUTED));
            } else {
                h.push_str(grid_open());
                for (id, c) in &owned {
                    h.push_str(&slot_html(
                        id,
                        Some(*c),
                        None,
                        st.sel_bag.as_deref() == Some(id),
                        false,
                        "eco-sel-bag",
                        id,
                    ));
                }
                h.push_str("</div>");
                if let Some(id) = &st.sel_bag {
                    if let Some(def) = item_by_id(id) {
                        h.push_str(&annotation_html(id));
                        let eff = effect_line(def, false);
                        let edible = def.hunger.unwrap_or(0) > 0
                            || def.heal.unwrap_or(0) > 0
                            || def.cure_poison.unwrap_or(false);
                        h.push_str("<div style=\"display:flex;gap:8px;align-items:center;margin-top:8px;flex-wrap:wrap\">");
                        if !eff.is_empty() {
                            h.push_str(&eff);
                        }
                        if edible {
                            h.push_str(&format!(
                                "<button type=\"button\" data-wb-act=\"eco-eat\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                                id,
                                ECO_BTN,
                                if def.heal.unwrap_or(0) > 0 && def.hunger.unwrap_or(0) == 0 { "使う" } else { "食べる" }
                            ));
                        }
                        h.push_str(&format!(
                            "<input data-wb-eco-drop-count type=\"number\" min=\"1\" max=\"99\" value=\"1\" style=\"width:64px;min-height:36px;padding:4px 8px;border-radius:8px\" />\
                             <button type=\"button\" data-wb-act=\"eco-drop\" data-wb-arg=\"{}\" style=\"{}\">捨てる</button></div>",
                            id, ECO_BTN
                        ));
                    }
                }
            }
        }
        "shop" => {
            h.push_str(grid_open());
            for (id, price) in &shop_items {
                h.push_str(&slot_html(
                    id,
                    None,
                    Some(&price.to_string()),
                    st.sel_shop.as_deref() == Some(id),
                    false,
                    "eco-sel-shop",
                    id,
                ));
            }
            h.push_str("</div>");
            if let Some(id) = &st.sel_shop {
                if let Some((_, price)) = shop_items.iter().find(|(i, _)| i == id) {
                    h.push_str(&annotation_html(id));
                    if let Some(def) = item_by_id(id) {
                        let eff = effect_line(def, true);
                        if !eff.is_empty() {
                            h.push_str(&format!("<div style=\"margin-top:6px\">{}</div>", eff));
                        }
                    }
                    h.push_str(&format!(
                        "<div style=\"margin-top:8px\"><button type=\"button\" data-wb-act=\"eco-buy\" data-wb-arg=\"{}\" style=\"{}\">買う（{} コイン）</button></div>",
                        id,
                        ECO_BTN,
                        fmt_num(*price)
                    ));
                }
            }
        }
        "sell" => {
            let owned = owned_items(&profile.items);
            let sellable: Vec<(&str, i64, i64)> = owned
                .iter()
                .filter_map(|(id, c)| {
                    item_by_id(id).and_then(|d| {
                        if d.price > 0 {
                            Some((*id, *c, crate::wb_items::sell_price(d)))
                        } else {
                            None
                        }
                    })
                })
                .collect();
            if sellable.is_empty() {
                h.push_str(&format!(
                    "<p style=\"{}\">売れるものがありません</p>",
                    ECO_MUTED
                ));
            } else {
                h.push_str(grid_open());
                for (id, c, price) in &sellable {
                    h.push_str(&slot_html(
                        id,
                        Some(*c),
                        Some(&price.to_string()),
                        st.sel_sell.as_deref() == Some(id),
                        false,
                        "eco-sel-sell",
                        id,
                    ));
                }
                h.push_str("</div>");
                if let Some(id) = &st.sel_sell {
                    if let Some((_, _, price)) = sellable.iter().find(|(i, _, _)| i == id) {
                        h.push_str(&annotation_html(id));
                        h.push_str(&format!(
                            "<div style=\"margin-top:8px\"><button type=\"button\" data-wb-act=\"eco-sell\" data-wb-arg=\"{}\" style=\"{}\">売る（{} コイン）</button></div>",
                            id,
                            ECO_BTN,
                            fmt_num(*price)
                        ));
                    }
                }
            }
        }
        "craft" => {
            let (liquid, smoke) = craft_mix_colors(&st.craft_set, st.craft_hint.as_deref());
            let total_set: i64 = st.craft_set.iter().map(|(_, c)| *c).sum();
            let phase = if st.craft_busy {
                ((now_ms - st.craft_started_ms) / 2400.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut smokes = String::new();
            for (i, (left, size)) in [(38.0f64, 26.0f64), (50.0, 32.0), (62.0, 38.0)]
                .iter()
                .enumerate()
            {
                let op = if st.craft_busy {
                    0.55 + phase * 0.45
                } else if total_set > 0 {
                    0.6
                } else {
                    0.3
                };
                let ty = if st.craft_busy {
                    -phase * 22.0 - i as f64 * 4.0
                } else {
                    -(i as f64) * 3.0
                };
                let sc = 1.0 + if st.craft_busy { phase * 0.7 } else { 0.0 } + i as f64 * 0.15;
                smokes.push_str(&format!(
                    "<span style=\"position:absolute;left:{left}%;bottom:6px;width:{size}px;height:{size}px;border-radius:50%;background:{smoke};filter:blur(6px);opacity:{op:.2};transform:translateY({ty:.1}px) scale({sc:.2})\"></span>"
                ));
            }
            let mut slots = String::new();
            for i in 0..4 {
                match st.craft_set.get(i) {
                    Some((id, c)) => slots.push_str(&slot_html(
                        id,
                        Some(*c),
                        None,
                        false,
                        st.craft_busy,
                        "eco-craft-remove",
                        id,
                    )),
                    None => slots.push_str("<span style=\"display:inline-block;width:48px;height:48px;border-radius:10px;border:1px dashed rgba(255,255,255,0.3)\"></span>"),
                }
            }
            let crafted_html = match &st.crafted {
                Some((id, rare)) => {
                    let def = item_by_id(id);
                    let name = def.map(|d| d.name).unwrap_or(id.as_str());
                    let icon = def
                        .and_then(|d| d.icon())
                        .map(|u| format!("<img src=\"{}\" alt=\"\" width=\"34\" height=\"34\" style=\"image-rendering:pixelated\" />", esc(&u)))
                        .unwrap_or_default();
                    format!(
                        "<div style=\"position:absolute;left:50%;bottom:26px;transform:translateX(-50%);text-align:center;animation:wbCraftPop 0.45s\">{}{}<div style=\"font-size:12px;font-weight:700\">{}ができた{}</div></div>",
                        icon,
                        "",
                        esc(name),
                        match rare {
                            Some(r) => format!("（{}も）", esc(item_by_id(r).map(|d| d.name).unwrap_or(r.as_str()))),
                            None => String::new(),
                        }
                    )
                }
                None => String::new(),
            };
            h.push_str(&format!(
                "<style>@keyframes wbCraftPop{{0%{{opacity:0;transform:translateX(-50%) translateY(10px) scale(0.4)}}60%{{opacity:1;transform:translateX(-50%) translateY(-4px) scale(1.15)}}100%{{transform:translateX(-50%) scale(1)}}}}@keyframes wbCraftShake{{0%,100%{{transform:translateX(0)}}25%{{transform:translateX(-2px)}}75%{{transform:translateX(2px)}}}}</style>\
                 <div style=\"position:relative;border:1px solid rgba(255,255,255,0.14);border-radius:12px;padding:10px 10px 12px;background:rgba(255,255,255,0.03);overflow:hidden;margin-top:12px\">\
                 {}<div style=\"position:absolute;left:50%;bottom:0;transform:translateX(-50%);width:150px;height:16px;border-radius:50%;background:{}\"></div>\
                 <div style=\"display:flex;gap:8px;justify-content:center;position:relative;{}\">{}</div>{}\
                 <div style=\"text-align:center;margin-top:10px;position:relative\"><button type=\"button\" data-wb-act=\"eco-craft-fire\" style=\"{}\"{}>火を入れる</button></div>{}</div>",
                smokes,
                liquid,
                if st.craft_busy { "animation:wbCraftShake 0.3s infinite;" } else { "" },
                slots,
                crafted_html,
                ECO_BTN,
                if st.craft_busy || st.craft_set.is_empty() { " disabled" } else { "" },
                if st.craft_busy {
                    format!("<div style=\"height:6px;border-radius:3px;background:rgba(255,255,255,0.12);margin-top:10px;position:relative\"><div style=\"height:100%;border-radius:3px;background:{};width:{:.0}%;transition:width 0.08s linear\"></div></div>", smoke, phase * 100.0)
                } else {
                    String::new()
                }
            ));
            // かばん側（残量表示）。
            h.push_str(grid_open());
            for (id, c) in owned_items(&profile.items) {
                let used = st
                    .craft_set
                    .iter()
                    .find(|(i, _)| i == id)
                    .map(|(_, n)| *n)
                    .unwrap_or(0);
                let remain = c - used;
                if remain <= 0 {
                    continue;
                }
                h.push_str(&slot_html(
                    id,
                    Some(remain),
                    None,
                    false,
                    st.craft_busy,
                    "eco-craft-add",
                    id,
                ));
            }
            h.push_str("</div>");
            // 発見した組み合わせ。
            if !profile.discovered_recipes.is_empty() {
                h.push_str("<p style=\"font-size:13px;font-weight:700;margin:14px 0 8px\">発見した組み合わせ</p>");
                h.push_str(grid_open());
                for rid in &profile.discovered_recipes {
                    if let Some(r) = crate::wb_items::recipe_by_id(rid) {
                        h.push_str(&slot_html(
                            r.output,
                            if r.output_count > 1 {
                                Some(r.output_count)
                            } else {
                                None
                            },
                            None,
                            st.sel_discovered.as_deref() == Some(rid.as_str()),
                            false,
                            "eco-sel-discovered",
                            rid,
                        ));
                    }
                }
                h.push_str("</div>");
                if let Some(rid) = &st.sel_discovered {
                    if let Some(r) = crate::wb_items::recipe_by_id(rid) {
                        h.push_str(&annotation_html(r.output));
                        let mats: Vec<String> = r
                            .inputs
                            .iter()
                            .map(|(i, n)| {
                                format!("{}×{}", item_by_id(i).map(|d| d.name).unwrap_or(i), n)
                            })
                            .collect();
                        h.push_str(&format!(
                            "<p style=\"opacity:0.7;font-size:12px;margin:6px 0 0\">{}</p>",
                            esc(&mats.join(" + "))
                        ));
                    }
                }
            }
            // 強化。
            if can_work("enhance") {
                h.push_str("<div style=\"border-top:1px solid rgba(255,255,255,0.12);margin-top:14px;padding-top:10px\"><p style=\"font-size:13px;font-weight:700;margin:0 0 8px\">道具の強化</p>");
                let tools: Vec<&crate::wb_items::ItemDef> = ITEMS
                    .iter()
                    .filter(|d| {
                        d.tool.is_some() && profile.items.get(d.id).copied().unwrap_or(0) > 0
                    })
                    .collect();
                h.push_str(grid_open());
                for d in &tools {
                    let level = profile.enhance.get(d.id).copied().unwrap_or(0);
                    let flash = st
                        .enhance_flash
                        .as_ref()
                        .map(|(fid, _)| fid == d.id)
                        .unwrap_or(false);
                    let badge = if level > 0 {
                        format!("+{level}")
                    } else {
                        String::new()
                    };
                    h.push_str(&format!(
                        "<span style=\"border-radius:10px;{}\">{}</span>",
                        if flash {
                            "background:rgba(255,210,62,0.35);transition:background 0.6s"
                        } else {
                            ""
                        },
                        slot_html(
                            d.id,
                            None,
                            if level > 0 {
                                Some(badge.as_str())
                            } else {
                                None
                            },
                            st.sel_enhance.as_deref() == Some(d.id),
                            false,
                            "eco-sel-enhance",
                            d.id,
                        )
                    ));
                }
                h.push_str("</div>");
                if let Some(id) = &st.sel_enhance {
                    if let Some(def) = item_by_id(id) {
                        let level = profile.enhance.get(id).copied().unwrap_or(0);
                        h.push_str(&annotation_html(id));
                        if level >= crate::wb_profile::ENHANCE_MAX_LEVEL {
                            h.push_str(&format!(
                                "<p style=\"margin:6px 0 0\"><span style=\"font-size:13px\">{}</span> <span style=\"{}\">最大</span></p>",
                                "+".repeat(level as usize),
                                ECO_MUTED
                            ));
                        } else if let Some((mat, cnt)) =
                            crate::wb_profile::enhance_material(def.tier.unwrap_or(0))
                        {
                            let have = profile.items.get(mat).copied().unwrap_or(0);
                            let cost = crate::wb_profile::ENHANCE_BASE_COST * (level + 1);
                            h.push_str(&format!(
                                "<p style=\"margin:6px 0 0\"><span style=\"font-size:13px\">{}</span> <span style=\"{}\">{}×{}（所持 {}）・{} コイン</span></p>\
                                 <div style=\"margin-top:8px\"><button type=\"button\" data-wb-act=\"eco-enhance\" data-wb-arg=\"{}\" style=\"{}\">強化する</button></div>",
                                if level > 0 { "+".repeat(level as usize) } else { "未強化".to_string() },
                                ECO_MUTED,
                                esc(item_by_id(mat).map(|d| d.name).unwrap_or(mat)),
                                cnt,
                                have,
                                fmt_num(cost),
                                id,
                                ECO_BTN
                            ));
                        }
                    }
                }
                h.push_str("</div>");
            }
            let _ = CROPS;
        }
        "steal" => {
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:12px\"><strong>steal</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"eco-steal-refresh\" style=\"{}\">対象を更新</button></div>",
                ECO_BTN
            ));
            if st.steal_targets.is_empty() {
                h.push_str(&format!(
                    "<p style=\"{}\">いま対象にできる相手がいません</p>",
                    ECO_MUTED
                ));
            } else {
                for (id, name) in &st.steal_targets {
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;align-items:center;padding:7px 0;border-bottom:1px solid rgba(255,255,255,0.08)\"><span style=\"flex:1\">{}</span><button type=\"button\" data-wb-act=\"eco-steal\" data-wb-arg=\"{}\" style=\"{}\">steal</button></div>",
                        esc(name),
                        esc(id),
                        ECO_BTN
                    ));
                }
            }
        }
        "exchange" => {
            let t = st.token.clone().unwrap_or(Value::Null);
            let available = jbool(&t, "available");
            let rate = if t.get("rate").map(|v| !v.is_null()).unwrap_or(false) {
                Some(jnum(&t, "rate").unwrap_or(0.0))
            } else {
                None
            };
            let prev = jnum(&t, "prevRate");
            let bal = jnum(&t, "balance").unwrap_or(0.0);
            let halted = jbool(&t, "halted");
            h.push_str("<div style=\"display:flex;gap:8px;align-items:baseline;margin-top:12px;flex-wrap:wrap\"><strong>アゴトークン</strong>");
            match rate {
                Some(r) => {
                    h.push_str(&format!(
                        "<span style=\"font-size:18px\">{}</span><span style=\"font-size:12px\"> コイン</span>",
                        {
                            let s = format!("{:.2}", r);
                            let (ip, fp) = s.split_once('.').unwrap_or((&s, "00"));
                            let mut grouped = String::new();
                            for (i, c) in ip.chars().enumerate() {
                                if i > 0 && (ip.len() - i) % 3 == 0 {
                                    grouped.push(',');
                                }
                                grouped.push(c);
                            }
                            format!("{}.{}", grouped, fp)
                        }
                    ));
                    if let Some(p) = prev {
                        let diff = r - p;
                        h.push_str(&format!(
                            "<span style=\"font-size:12px;color:{}\">{} {:.2}</span>",
                            if diff >= 0.0 { "#7ee787" } else { "#ff9c9c" },
                            if diff >= 0.0 { "+" } else { "" },
                            diff
                        ));
                    }
                }
                None => h.push_str("<span style=\"font-size:18px\">—</span>"),
            }
            h.push_str(&format!(
                "<span style=\"font-size:13px\">保有 {}</span></div>",
                fmt_tokens(bal)
            ));
            if !available {
                h.push_str("<p style=\"font-size:13px;margin:8px 0 0\">市場に接続できません</p>");
            } else if halted {
                let reason = jstr(&t, "haltReason");
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:8px 0 0\">{}</p>",
                    esc(if reason.is_empty() {
                        "取引を一時停止しています"
                    } else {
                        &reason
                    })
                ));
            }
            let history: Vec<f64> = jarr(&t, "history")
                .iter()
                .filter_map(|v| v.as_f64().or_else(|| jnum(v, "rate")))
                .collect();
            if history.len() >= 2 {
                let hmax = history.iter().cloned().fold(1.0f64, f64::max);
                let hmin = history.iter().cloned().fold(0.0f64, f64::min);
                let pts: Vec<String> = history
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let x = i as f64 / (history.len() - 1) as f64 * 260.0;
                        let y = 36.0 - (r - hmin) / (hmax - hmin).max(1.0) * 32.0;
                        format!("{:.1},{:.1}", x, y)
                    })
                    .collect();
                h.push_str(&format!(
                    "<svg viewBox=\"0 0 260 40\" style=\"width:100%;height:40px;margin-top:8px\"><polyline points=\"{}\" fill=\"none\" stroke=\"#ffd23e\" stroke-width=\"1.5\" /></svg>",
                    pts.join(" ")
                ));
            }
            let buy_disabled = rate.is_none() || halted;
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px;flex-wrap:wrap\">\
                 <input data-wb-eco-buy-amount type=\"number\" min=\"10\" value=\"1000\" style=\"width:96px;min-height:36px;padding:4px 8px;border-radius:8px\" />\
                 <span style=\"font-size:13px\">コインで買う</span><span data-wb-eco-buy-quote style=\"font-size:12px\"></span>\
                 <button type=\"button\" data-wb-act=\"eco-token-buy\" style=\"{}\"{}>買う</button></div>",
                ECO_BTN,
                if buy_disabled { " disabled" } else { "" }
            ));
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:8px;flex-wrap:wrap\">\
                 <input data-wb-eco-sell-amount type=\"number\" min=\"0\" step=\"0.01\" value=\"\" style=\"width:96px;min-height:36px;padding:4px 8px;border-radius:8px\" />\
                 <span style=\"font-size:13px\">枚売る</span><span data-wb-eco-sell-quote style=\"font-size:12px\"></span>\
                 <button type=\"button\" data-wb-act=\"eco-token-sell\" style=\"{}\"{}>売る</button></div>",
                ECO_BTN,
                if buy_disabled { " disabled" } else { "" }
            ));
            let legacy = profile.items.get("ago_token").copied().unwrap_or(0);
            if legacy > 0 {
                h.push_str(&format!(
                    "<div style=\"display:flex;gap:8px;align-items:center;margin-top:8px\"><span style=\"font-size:13px\">旧トークン {} 枚</span><button type=\"button\" data-wb-act=\"eco-token-convert\" style=\"{}\"{}>本物に変換</button></div>",
                    legacy,
                    ECO_BTN,
                    if !available { " disabled" } else { "" }
                ));
            }
            let _ = (quote_buy_tokens, quote_sell_aga);
        }
        "bank" => {
            h.push_str(&format!(
                "<p style=\"font-size:14px;font-weight:700;margin:12px 0 8px\">送金</p>\
                 <div style=\"display:flex;gap:8px;flex-wrap:wrap\">\
                 <input data-wb-eco-transfer-to type=\"text\" inputmode=\"numeric\" placeholder=\"相手の Discord ID\" style=\"flex:1 1 160px;min-height:36px;padding:4px 8px;border-radius:8px\" />\
                 <input data-wb-eco-transfer-amount type=\"number\" min=\"1\" placeholder=\"金額\" style=\"width:110px;min-height:36px;padding:4px 8px;border-radius:8px\" />\
                 <button type=\"button\" data-wb-act=\"eco-transfer\" style=\"{}\">送金する</button></div>",
                ECO_BTN
            ));
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:14px\"><strong>履歴</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"eco-bridge-refresh\" style=\"{}\">更新</button></div>",
                ECO_BTN
            ));
            let ops = st.bridge.as_ref().map(|b| jarr(b, "ops")).unwrap_or(&[]);
            if ops.is_empty() {
                h.push_str(&format!(
                    "<p style=\"{}\">まだコインの移動はありません。</p>",
                    ECO_MUTED
                ));
            } else {
                for op in ops {
                    let applied = if op
                        .get("appliedAmount")
                        .map(|v| !v.is_null())
                        .unwrap_or(false)
                    {
                        ji(op, "appliedAmount")
                    } else {
                        ji(op, "amount")
                    };
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;padding:7px 0;border-bottom:1px solid rgba(255,255,255,0.08);font-size:13px\"><strong>{}</strong><span style=\"opacity:0.65\">{}</span><span>{} コイン</span><span style=\"flex:1\"></span><span style=\"opacity:0.65\">{}</span></div>",
                        op_kind_label(&jstr(op, "kind")),
                        esc(&jstr(op, "reason")),
                        fmt_num(applied),
                        op_status_label(&jstr(op, "status"))
                    ));
                }
            }
        }
        _ => {}
    }

    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// 闘技場（WorldBoxArenaPanel.tsx）
// ---------------------------------------------------------------------------

pub struct ArenaState {
    pub load: LoadState,
    pub arena: Option<Value>,
    pub pvp: Option<Value>,
    pub tournament: Option<Value>,
    pub msg: Option<String>,
    pub pvp_msg: Option<String>,
    pub pvp_outcome: Option<String>,
    pub busy: bool,
}

impl Default for ArenaState {
    fn default() -> Self {
        ArenaState {
            load: LoadState::Loading,
            arena: None,
            pvp: None,
            tournament: None,
            msg: None,
            pvp_msg: None,
            pvp_outcome: None,
            busy: false,
        }
    }
}

pub fn arena_error_label(code: &str) -> String {
    match code {
        "not_at_arena" => "闘技場にいません",
        "session_active" => "進行中の試合があります",
        "no_session" => "試合が始まっていません",
        "insufficient_balance" => "コインが足りません",
        "not_your_turn" => "相手の番です",
        "payment_pending" => "参加費を処理中です。少し待ってください",
        "payment_failed" => "参加費の支払いに失敗しました",
        "tournament_closed" => "大会は締め切られました",
        "tournament_full" => "大会は満員です",
        "bad_tier" => "相手が不正です",
        "bad_move" => "手が不正です",
        "unauthorized" => "ログインが必要です",
        "economy_unavailable" => "いま闘技場を使えません",
        _ => "受け付けられませんでした",
    }
    .to_string()
}

pub fn tier_size_label(id: &str) -> Option<&'static str> {
    match id {
        "slime" => Some("小さい"),
        "golem" => Some("大きい"),
        "dragon" => Some("巨大"),
        _ => None,
    }
}

pub fn tournament_round_label(round: i64, total_matches: i64) -> String {
    let last_round = if total_matches <= 1 {
        0
    } else if total_matches <= 3 {
        1
    } else {
        2
    };
    if round >= last_round {
        "決勝".to_string()
    } else if round == 1 {
        "準決勝".to_string()
    } else {
        format!("{}回戦", round + 1)
    }
}

const ARENA_BTN: &str = "min-height:40px;padding:6px 14px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:14px;cursor:pointer";

fn hp_bar(hp: i64, max: i64, enemy: bool) -> String {
    let pct = if max > 0 {
        (hp as f64 / max as f64 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!(
        "<div style=\"height:12px;border-radius:6px;background:rgba(255,255,255,0.15);overflow:hidden\"><div style=\"height:100%;width:{:.1}%;background:{};transition:width 0.25s\"></div></div>",
        pct,
        if enemy { "#e5534b" } else { "#3fb950" }
    )
}

fn log_lines(log: &[Value]) -> String {
    let mut h =
        String::from("<div style=\"display:flex;flex-direction:column;gap:2px;margin-top:8px\">");
    for l in log {
        let t = l
            .as_str()
            .map(|s| s.to_string())
            .unwrap_or_else(|| jstr(l, "text"));
        h.push_str(&format!(
            "<p style=\"font-size:12px;opacity:0.85;margin:0\">{}</p>",
            esc(&t)
        ));
    }
    h.push_str("</div>");
    h
}

pub fn arena_html(st: &ArenaState) -> String {
    let mut h = String::from(
        "<div style=\"position:sticky;top:-16px;margin:-16px -16px 10px;padding:16px 16px 8px;background:rgba(12,14,22,0.98);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:16px\">闘技場</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    match st.load {
        LoadState::Loading => {
            h.push_str("<p style=\"font-size:13px;margin:0\">読み込み中…</p>");
            return h;
        }
        LoadState::Guest => {
            h.push_str("<p style=\"font-size:13px;margin:0\">Discord ログインが必要です</p>");
            return h;
        }
        LoadState::Unavailable => {
            h.push_str("<p style=\"font-size:13px;margin:0\">いま闘技場を使えません</p>");
            return h;
        }
        LoadState::Ready => {}
    }
    let arena = st.arena.clone().unwrap_or(Value::Null);
    let session = arena.get("session").filter(|s| !s.is_null()).cloned();
    let outcome = jstr(&arena, "outcome");
    let pvp = st.pvp.clone().unwrap_or(Value::Null);
    let duel = pvp.get("duel").filter(|s| !s.is_null()).cloned();

    h.push_str(&format!(
        "<p style=\"font-size:13px;margin:0 0 10px\">残高 {} ／ 攻撃力 {}</p>",
        if arena
            .get("effectiveBalance")
            .map(|v| !v.is_null())
            .unwrap_or(false)
        {
            fmt_num(ji(&arena, "effectiveBalance"))
        } else {
            "―".to_string()
        },
        ji(&arena, "attack")
    ));

    if !outcome.is_empty() {
        h.push_str(&format!(
            "<div style=\"text-align:center\"><p style=\"font-size:20px;font-weight:700;margin:6px 0\">{}</p>\
             <button type=\"button\" data-wb-act=\"arena-next\" style=\"{}\">次へ</button></div>",
            if outcome == "win" { "勝利" } else { "敗北" },
            ARENA_BTN
        ));
    } else if let Some(sess) = &session {
        let state = jstr(sess, "state");
        h.push_str(&format!(
            "<p style=\"font-size:14px;font-weight:700;margin:0 0 6px\">{}（{} 手目）</p>",
            esc(&jstr(sess, "tierName")),
            ji(sess, "turn")
        ));
        h.push_str(&hp_bar(ji(sess, "enemyHp"), ji(sess, "enemyHpMax"), true));
        h.push_str(&format!(
            "<p style=\"font-size:13px;margin:8px 0 4px\">自分 HP {}</p>",
            ji(sess, "playerHp")
        ));
        h.push_str(&hp_bar(
            ji(sess, "playerHp"),
            ji(sess, "playerHpMax"),
            false,
        ));
        if state == "paying" {
            h.push_str("<p style=\"font-size:13px;margin:10px 0 0\">参加費を処理中…</p>");
        } else {
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;margin-top:12px\">\
                 <button type=\"button\" data-wb-act=\"arena-act\" data-wb-arg=\"attack\" style=\"flex:1;{}\">たたかう</button>\
                 <button type=\"button\" data-wb-act=\"arena-act\" data-wb-arg=\"heavy\" style=\"flex:1;{}\">強攻撃</button>\
                 <button type=\"button\" data-wb-act=\"arena-act\" data-wb-arg=\"guard\" style=\"flex:1;{}\">まもる</button></div>",
                ARENA_BTN, ARENA_BTN, ARENA_BTN
            ));
        }
        h.push_str(&log_lines(jarr(sess, "log")));
        h.push_str("<div style=\"margin-top:10px\"><button type=\"button\" data-wb-act=\"arena-forfeit\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">棄権する</button></div>");
    } else if duel.is_none() {
        h.push_str("<div style=\"display:grid;gap:8px\">");
        for t in jarr(&arena, "tiers") {
            let id = jstr(t, "id");
            let name = jstr(t, "name");
            let label = match tier_size_label(&id) {
                Some(s) => format!("{}（{}）", name, s),
                None => name,
            };
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"arena-start\" data-wb-arg=\"{}\" style=\"display:flex;justify-content:space-between;{}\"><span>{}</span><span>参加費 {} ・ 勝てば賞金</span></button>",
                esc(&id),
                ARENA_BTN,
                esc(&label),
                fmt_num(ji(t, "fee"))
            ));
        }
        h.push_str("</div>");
    }

    // PvP 部。
    if session.is_none() && st.pvp.is_some() {
        h.push_str("<div style=\"margin-top:16px;border-top:1px solid rgba(255,255,255,0.12);padding-top:12px\"><p style=\"font-size:14px;font-weight:700;margin:0 0 8px\">対人戦</p>");
        if let Some(oc) = &st.pvp_outcome {
            h.push_str(&format!(
                "<div style=\"text-align:center\"><p style=\"font-size:20px;font-weight:700;margin:6px 0\">{}</p>\
                 <button type=\"button\" data-wb-act=\"pvp-next\" style=\"{}\">次へ</button></div>",
                if oc == "win" { "勝利" } else { "敗北" },
                ARENA_BTN
            ));
        } else if let Some(d) = &duel {
            let state = jstr(d, "state");
            h.push_str(&format!(
                "<p style=\"font-size:13px;margin:0 0 4px\">あいて HP {}</p>",
                ji(d, "opponentHp")
            ));
            h.push_str(&hp_bar(ji(d, "opponentHp"), ji(d, "opponentHpMax"), true));
            h.push_str(&format!(
                "<p style=\"font-size:13px;margin:8px 0 4px\">自分 HP {}</p>",
                ji(d, "yourHp")
            ));
            h.push_str(&hp_bar(ji(d, "yourHp"), ji(d, "yourHpMax"), false));
            if state == "paying" {
                h.push_str("<p style=\"font-size:13px;margin:10px 0 0\">参加費を処理中…</p>");
            } else {
                let your_turn = jbool(d, "yourTurn");
                h.push_str(&format!(
                    "<p style=\"font-size:13px;margin:10px 0 0\">{}（{} 手目）</p>",
                    if your_turn {
                        "あなたの番です"
                    } else {
                        "相手の番です"
                    },
                    ji(d, "turnNo")
                ));
                h.push_str(&format!(
                    "<div style=\"display:flex;gap:8px;margin-top:8px\">\
                     <button type=\"button\" data-wb-act=\"pvp-act\" data-wb-arg=\"attack\" style=\"flex:1;{}\"{}>たたかう</button>\
                     <button type=\"button\" data-wb-act=\"pvp-act\" data-wb-arg=\"heavy\" style=\"flex:1;{}\"{}>強攻撃</button>\
                     <button type=\"button\" data-wb-act=\"pvp-act\" data-wb-arg=\"guard\" style=\"flex:1;{}\"{}>まもる</button></div>",
                    ARENA_BTN,
                    if your_turn { "" } else { " disabled" },
                    ARENA_BTN,
                    if your_turn { "" } else { " disabled" },
                    ARENA_BTN,
                    if your_turn { "" } else { " disabled" }
                ));
            }
            h.push_str(&log_lines(jarr(d, "log")));
            h.push_str("<div style=\"margin-top:10px\"><button type=\"button\" data-wb-act=\"pvp-forfeit\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">降参する</button></div>");
        } else if jbool(&pvp, "queued") {
            let pos = ji(&pvp, "queuePosition");
            h.push_str(&format!(
                "<p style=\"font-size:13px;margin:0 0 8px\">相手を待っています{}</p>\
                 <button type=\"button\" data-wb-act=\"pvp-leave\" style=\"{}\">やめる</button>",
                if pos > 0 {
                    format!("（{} 番目）", pos)
                } else {
                    String::new()
                },
                ARENA_BTN
            ));
        } else {
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"pvp-queue\" style=\"width:100%;display:flex;justify-content:space-between;{}\"><span>対戦相手を探す</span><span>参加費 100 → 賞金 240</span></button>",
                ARENA_BTN
            ));
        }
        if let Some(m) = &st.pvp_msg {
            h.push_str(&format!(
                "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                esc(m)
            ));
        }
        h.push_str("</div>");
    }

    // 大会部。
    if outcome.is_empty() && session.is_none() {
        if let Some(t) = &st.tournament {
            let status = jstr(t, "status");
            h.push_str("<div style=\"margin-top:16px;border-top:1px solid rgba(255,255,255,0.12);padding-top:12px\"><p style=\"font-size:14px;font-weight:700;margin:0 0 8px\">大会</p>");
            match status.as_str() {
                "entry" => {
                    h.push_str(&format!(
                        "<p style=\"font-size:13px;margin:0 0 8px\">募集中（{}/{}人）・賞金総額 {}</p>",
                        ji(t, "entrantCount"),
                        ji(t, "maxEntrants"),
                        fmt_num(ji(t, "prizePool"))
                    ));
                    if jbool(t, "entered") {
                        h.push_str("<p style=\"font-size:13px;margin:0\">参加済みです</p>");
                    } else {
                        h.push_str(&format!(
                            "<button type=\"button\" data-wb-act=\"arena-tournament-enter\" style=\"width:100%;display:flex;justify-content:space-between;{}\"><span>参加する</span><span>参加費 {}</span></button>",
                            ARENA_BTN,
                            fmt_num(ji(t, "fee"))
                        ));
                    }
                }
                "running" => {
                    h.push_str(&format!(
                        "<p style=\"font-size:13px;margin:0\">開催中（{}/{}試合決着）・賞金総額 {}</p>",
                        ji(t, "decidedMatches"),
                        ji(t, "totalMatches"),
                        fmt_num(ji(t, "prizePool"))
                    ));
                    if jbool(t, "entered") {
                        if let Some(m) = t.get("myMatch").filter(|v| !v.is_null()) {
                            let mstate = jstr(m, "state");
                            let note = match mstate.as_str() {
                                "pending" => " — 対戦相手を待っています".to_string(),
                                "dueling" => " — 決闘中です。対人戦で戦ってください".to_string(),
                                "done" => {
                                    if jbool(m, "won") {
                                        " — 勝利".to_string()
                                    } else {
                                        " — 敗退".to_string()
                                    }
                                }
                                _ => String::new(),
                            };
                            h.push_str(&format!(
                                "<p style=\"font-size:13px;margin:6px 0 0\">{}{}</p>",
                                tournament_round_label(ji(m, "round"), ji(t, "totalMatches")),
                                note
                            ));
                        }
                    }
                }
                "done" => {
                    let champ = t.get("champion").and_then(|v| v.as_str()).unwrap_or("");
                    let label = match champ {
                        "you" => format!("優勝 — 賞金 {}", fmt_num(ji(t, "prizePool"))),
                        "decided" => "優勝者が決まりました".to_string(),
                        _ => "不成立 — 参加費を返金します".to_string(),
                    };
                    h.push_str(&format!(
                        "<p style=\"font-size:13px;margin:0\">{}</p>",
                        label
                    ));
                }
                _ => {
                    h.push_str(&format!(
                        "<button type=\"button\" data-wb-act=\"arena-tournament-enter\" style=\"width:100%;display:flex;justify-content:space-between;{}\"><span>大会に参加する</span><span>参加費 {} → 優勝賞金は参加費の総額</span></button>",
                        ARENA_BTN,
                        fmt_num(ji(t, "fee"))
                    ));
                }
            }
            h.push_str("</div>");
        }
    }

    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// 競馬（WorldBoxRacingPanel.tsx）
// ---------------------------------------------------------------------------

pub struct RacingState {
    pub load: LoadState,
    pub data: Option<Value>,
    pub sel_horse: Option<String>,
    pub bet_type: String,
    pub amount: i64,
    pub msg: Option<String>,
    pub busy: bool,
    pub server_now: f64,
    pub client_now: f64,
}

impl Default for RacingState {
    fn default() -> Self {
        RacingState {
            load: LoadState::Loading,
            data: None,
            sel_horse: None,
            bet_type: "win".to_string(),
            amount: 500,
            msg: None,
            busy: false,
            server_now: 0.0,
            client_now: 0.0,
        }
    }
}

pub const BET_PRESETS: [i64; 4] = [100, 500, 1000, 5000];

pub fn coat_color(coat: &str) -> (&'static str, &'static str) {
    match coat {
        "鹿毛" => ("#8a5a2b", "#fff"),
        "栗毛" => ("#c07a30", "#fff"),
        "黒鹿毛" => ("#4a3220", "#fff"),
        "芦毛" => ("#b9bcc2", "#222"),
        "青鹿毛" => ("#3a2e28", "#fff"),
        "青毛" => ("#23232b", "#fff"),
        "栃栗毛" => ("#6e3b16", "#fff"),
        "白毛" => ("#f2f2ee", "#222"),
        _ => ("#666", "#fff"),
    }
}

pub fn racing_error_label(code: &str) -> String {
    match code {
        "not_at_racecourse" => "馬券カウンターの前にいません",
        "betting_closed" => "締め切りました",
        "bet_failed" => "コインが足りません",
        "invalid_bet" => "その馬券は買えません",
        "economy_unavailable" => "いま競馬場を使えません",
        "unauthorized" => "ログインが必要です",
        _ => "受け付けられませんでした",
    }
    .to_string()
}

pub fn fmt_countdown(ms: f64) -> String {
    if ms <= 0.0 {
        return "0:00".to_string();
    }
    let s = (ms / 1000.0).floor() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

const RACE_BTN: &str = "min-height:40px;padding:6px 14px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:14px;cursor:pointer";
const RACE_CHIP: &str = "min-height:36px;padding:4px 12px;border-radius:999px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";
const RACE_CHIP_ON: &str = "min-height:36px;padding:4px 12px;border-radius:999px;border:1px solid #e8b93e;background:rgba(232,185,62,0.2);color:#fff;font-size:13px;cursor:pointer";

pub fn racing_html(st: &RacingState, now_ms: f64, fmt_clock: &dyn Fn(f64) -> String) -> String {
    let mut h = String::new();
    let balance = st.data.as_ref().map(|d| ji(d, "balance"));
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-16px;margin:-16px -16px 10px;padding:12px 16px 10px;background:rgba(12,14,22,0.98);border-bottom:1px solid rgba(255,255,255,0.12);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:17px\">競馬場</strong><span style=\"flex:1\"></span>{}\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:36px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
        match balance {
            Some(b) => format!("<span style=\"font-size:13px\">{} コイン</span>", fmt_num(b)),
            None => String::new(),
        }
    ));
    match st.load {
        LoadState::Loading => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85;padding:12px 0\">読み込み中…</p>");
            return h;
        }
        LoadState::Guest => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85;padding:12px 0\">Discord ログインが必要です</p>");
            return h;
        }
        LoadState::Unavailable => {
            h.push_str("<p style=\"font-size:14px;opacity:0.85;padding:12px 0\">いま競馬場を使えません</p>");
            return h;
        }
        LoadState::Ready => {}
    }
    let Some(data) = &st.data else { return h };
    let next = data.get("next").cloned().unwrap_or(Value::Null);
    let est_server_now = st.server_now + (now_ms - st.client_now);
    let post_ms = jnum(&next, "postMs").unwrap_or(0.0);
    let closes_ms = jnum(&next, "closesAtMs").unwrap_or(0.0);
    let countdown_ms = closes_ms - est_server_now;
    let betting_open = jbool(&next, "bettingOpen");
    let running = data.get("running").filter(|v| !v.is_null()).cloned();

    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:baseline\"><span style=\"font-size:15px;font-weight:700\">{}競馬場</span><span style=\"font-size:12px;opacity:0.85\">{} {}m ・ {}</span><span style=\"flex:1\"></span><span style=\"font-size:12px\">{} 発走</span></div>",
        esc(&jstr(&next, "track")),
        esc(&jstr(&next, "surface")),
        ji(&next, "distanceM"),
        esc(&jstr(&next, "going")),
        fmt_clock(post_ms)
    ));
    let bar_pct = (countdown_ms / (25.0 * 60.0 * 1000.0) * 100.0).clamp(0.0, 100.0);
    h.push_str(&format!(
        "<div style=\"height:8px;border-radius:4px;background:rgba(255,255,255,0.15);margin-top:8px;overflow:hidden\"><div style=\"height:100%;width:{:.1}%;background:{};transition:width 1s linear\"></div></div>",
        bar_pct,
        if betting_open { "#e8b93e" } else { "#888" }
    ));
    h.push_str(&format!(
        "<p style=\"font-size:12px;margin:6px 0 10px\">{}</p>",
        if running.is_some() {
            "前のレースが発走中".to_string()
        } else if betting_open {
            format!("締切まで {}", fmt_countdown(countdown_ms))
        } else {
            "締め切りました".to_string()
        }
    ));

    // 馬行。
    let mut sel_entry: Option<Value> = None;
    for e in jarr(&next, "entries") {
        let horse_id = jstr(e, "horseId");
        let selected = st.sel_horse.as_deref() == Some(horse_id.as_str());
        if selected {
            sel_entry = Some(e.clone());
        }
        let (coat_bg, coat_fg) = coat_color(&jstr(e, "coat"));
        let form = jarr(e, "form");
        let form_txt = if form.is_empty() {
            "初出走".to_string()
        } else {
            form.iter()
                .map(|f| {
                    let a = f.as_array().cloned().unwrap_or_default();
                    format!(
                        "{}/{}",
                        a.first().and_then(|v| v.as_i64()).unwrap_or(0),
                        a.get(1).and_then(|v| v.as_i64()).unwrap_or(0)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let pop = e.get("popularity").cloned().unwrap_or(Value::Null);
        let votes = ji(&pop, "win") + ji(&pop, "place");
        let odds = e.get("odds").cloned().unwrap_or(Value::Null);
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"race-sel\" data-wb-arg=\"{}\" style=\"display:flex;gap:8px;align-items:center;width:100%;padding:7px 9px;border-radius:10px;text-align:left;margin-bottom:6px;border:{};background:{};color:#fff;cursor:pointer\">\
             <span style=\"width:22px;height:22px;border-radius:6px;background:{};color:{};font-size:12px;font-weight:700;display:inline-flex;align-items:center;justify-content:center\">{}</span>\
             <span style=\"flex:1;min-width:0\"><span style=\"display:block;font-size:14px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis\">{}</span>\
             <span style=\"display:block;font-size:11px;opacity:0.75\">{}{} ・ {} ・ {}</span></span>{}\
             <span style=\"font-size:13px;font-weight:700;min-width:44px;text-align:right\">{:.1}</span>\
             <span style=\"font-size:12px;min-width:40px;text-align:right\">{:.1}</span></button>",
            esc(&horse_id),
            if selected { "2px solid #e8b93e" } else { "1px solid rgba(255,255,255,0.18)" },
            if selected { "rgba(232,185,62,0.14)" } else { "rgba(255,255,255,0.05)" },
            coat_bg,
            coat_fg,
            ji(e, "gate"),
            esc(&jstr(e, "name")),
            esc(&jstr(e, "sex")),
            ji(e, "age"),
            esc(&jstr(e, "style")),
            form_txt,
            if votes > 0 {
                format!("<span style=\"font-size:11px\">{}票</span>", votes)
            } else {
                String::new()
            },
            jnum(&odds, "win").unwrap_or(0.0),
            jnum(&odds, "place").unwrap_or(0.0)
        ));
    }
    h.push_str("<p style=\"font-size:11px;opacity:0.7;text-align:right;margin:0 0 8px\">右: 単勝 / 複勝</p>");

    // 種別・金額チップ。
    h.push_str("<div style=\"display:flex;gap:8px;flex-wrap:wrap\">");
    for (t, label) in [("win", "単勝"), ("place", "複勝")] {
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"race-type\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
            t,
            if st.bet_type == t { RACE_CHIP_ON } else { RACE_CHIP },
            label
        ));
    }
    h.push_str("</div><div style=\"display:flex;gap:8px;flex-wrap:wrap;margin-top:8px\">");
    for a in BET_PRESETS {
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"race-amount\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
            a,
            if st.amount == a { RACE_CHIP_ON } else { RACE_CHIP },
            fmt_num(a)
        ));
    }
    h.push_str("</div>");

    let (buy_label, buy_enabled) = match &sel_entry {
        None => ("馬を選んでください".to_string(), false),
        Some(e) => {
            let odds = e.get("odds").cloned().unwrap_or(Value::Null);
            let o = if st.bet_type == "win" {
                jnum(&odds, "win").unwrap_or(0.0)
            } else {
                jnum(&odds, "place").unwrap_or(0.0)
            };
            (
                format!(
                    "{} の{} {} ・ {:.1}倍",
                    jstr(e, "name"),
                    if st.bet_type == "win" {
                        "単勝"
                    } else {
                        "複勝"
                    },
                    fmt_num(st.amount),
                    o
                ),
                betting_open && !st.busy,
            )
        }
    };
    h.push_str(&format!(
        "<button type=\"button\" data-wb-act=\"race-buy\" style=\"width:100%;margin-top:10px;font-weight:700;min-height:40px;padding:6px 14px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);cursor:pointer;{};{}\"{}>{}</button>",
        if buy_enabled { "background:#e8b93e;color:#221a05" } else { "background:rgba(255,255,255,0.12);color:#fff" },
        if st.busy { "opacity:0.6" } else { "" },
        if buy_enabled { "" } else { " disabled" },
        esc(&buy_label)
    ));
    let _ = RACE_BTN;
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:8px 0 0\">{}</p>",
            esc(m)
        ));
    }

    // 自分の馬券。
    let bets = jarr(data, "myBets");
    if !bets.is_empty() {
        h.push_str("<p style=\"font-size:13px;font-weight:700;margin:14px 0 6px\">自分の馬券</p>");
        for b in bets.iter().take(8) {
            let settle = jstr(b, "settle");
            let payout = ji(b, "payout");
            let state = if settle == "open" {
                "受付中".to_string()
            } else if settle == "void" {
                "無効".to_string()
            } else if payout > 0 {
                format!("+{}", fmt_num(payout))
            } else {
                "ハズレ".to_string()
            };
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;font-size:12px;padding:5px 8px;border-radius:8px;background:rgba(255,255,255,0.05);margin-bottom:4px\">\
                 <span>{}</span><span style=\"flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis\">{}</span>\
                 <span>{} {} ・ {:.1}倍</span><span style=\"font-weight:700;min-width:64px;text-align:right\">{}</span></div>",
                fmt_clock(jnum(b, "postMs").unwrap_or(0.0)),
                esc(&jstr(b, "horseName")),
                if jstr(b, "type") == "win" { "単勝" } else { "複勝" },
                fmt_num(ji(b, "amount")),
                jnum(b, "odds").unwrap_or(0.0),
                state
            ));
        }
    }

    // 前レース結果。
    if let Some(last) = data.get("last").filter(|v| !v.is_null()) {
        h.push_str(&format!(
            "<p style=\"font-size:13px;font-weight:700;margin:14px 0 6px\">前のレース ・ {}競馬場 {} {}m</p>",
            esc(&jstr(last, "track")),
            esc(&jstr(last, "surface")),
            ji(last, "distanceM")
        ));
        for p in jarr(last, "placings").iter().take(5) {
            let place = ji(p, "place");
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;font-size:13px;padding:4px 8px;border-radius:8px;margin-bottom:4px;background:{}\">\
                 <span style=\"font-weight:700;width:18px\">{}</span><span style=\"flex:1\">{}</span><span>{}</span></div>",
                if place <= 3 { "rgba(232,185,62,0.1)" } else { "rgba(255,255,255,0.04)" },
                place,
                esc(&jstr(p, "name")),
                esc(&jstr(p, "margin"))
            ));
        }
    }
    h
}

// ---------------------------------------------------------------------------
// ギルドボード（WorldBoxGuildBoardPanel.tsx）
// ---------------------------------------------------------------------------

use crate::wb_nations::NationsState;
use crate::wb_roles::{ADVENTURE_ROLES, MASTERY_THRESHOLDS};

pub struct GuildBoardState {
    pub tab: String,
    pub requests: Option<Value>,
    pub req_sel: Option<String>,
    pub form_item: String,
    pub req_msg: Option<String>,
    pub role_msg: Option<String>,
    pub board_posts: Vec<Value>,
    pub union_settings: Option<Value>,
    pub board_msg: Option<String>,
    pub picking_channel: bool,
    pub war: Option<Value>,
    pub war_msg: Option<String>,
    pub war_target: String,
    pub goals: Option<Value>,
    pub settings: Option<Value>,
    pub settings_msg: Option<String>,
    pub nation_msg: Option<String>,
}

impl Default for GuildBoardState {
    fn default() -> Self {
        GuildBoardState {
            tab: "requests".to_string(),
            requests: None,
            req_sel: None,
            form_item: ITEMS.first().map(|d| d.id.to_string()).unwrap_or_default(),
            req_msg: None,
            role_msg: None,
            board_posts: Vec::new(),
            union_settings: None,
            board_msg: None,
            picking_channel: false,
            war: None,
            war_msg: None,
            war_target: String::new(),
            goals: None,
            settings: None,
            settings_msg: None,
            nation_msg: None,
        }
    }
}

pub fn role_label(role: &str) -> &str {
    match role {
        "king" => "王",
        "minister" => "大臣",
        _ => "国民",
    }
}

pub fn request_error_label(code: &str) -> String {
    match code {
        "not_enough_coins" => "コインが足りません",
        "not_enough_items" => "アイテムが足りません",
        "too_many_guild" => "依頼がいっぱいです",
        "too_many_poster" => "自分の依頼がいっぱいです",
        "not_in_nation" => "国に所属していません",
        "not_at_guild_board" => "ギルドボードの前で操作してください",
        "invalid_reward" => "報酬が不正です",
        "invalid_count" => "個数が不正です",
        "unknown_item" => "アイテムが不正です",
        "not_found" => "依頼が見つかりません",
        "requests_unavailable" | "economy_unavailable" => "いま使えません",
        "economy_failed" => "受け付けられませんでした",
        "store_failed" => "保存に失敗しました",
        "unauthorized" => "ログインが必要です",
        "discord_required" => "Discord ログインが必要です",
        _ => "失敗しました",
    }
    .to_string()
}

pub fn war_error_label(code: &str) -> String {
    match code {
        "not_in_nation" => "国に所属していません",
        "not_at_guild_board" => "ギルドボードの前で操作してください",
        "forbidden_role" => "王か大臣だけができます",
        "same_nation" => "自国にはできません",
        "already_at_war" => "戦争中です",
        "declare_cooldown" => "まだ宣言できません",
        "nation_not_found" => "国が見つかりません",
        "not_at_war" => "戦争中ではありません",
        "not_attacker" => "攻撃側ではありません",
        "not_defender" => "防衛側ではありません",
        "too_far" => "首都の近くで操作してください",
        "too_soon" => "まだできません",
        "mark_full" => "マークは無傷です",
        "position_unknown" => "位置が分かりません",
        "wars_unavailable" => "いま使えません",
        "unauthorized" => "ログインが必要です",
        _ => "失敗しました",
    }
    .to_string()
}

pub fn settings_error_label(code: &str) -> String {
    match code {
        "king_only" => "王だけができます",
        "not_at_guild_board" => "ギルドボードの前で操作してください",
        "not_member" => "国民ではありません",
        "no_union" => "国に所属していません",
        "invalid_tax_rate" => "税率が不正です",
        "invalid_visibility" => "公開設定が不正です",
        "invalid_target" => "対象が不正です",
        "invalid_amount" => "金額が不正です",
        "insufficient_treasury" => "国庫が足りません",
        "withdraw_failed" => "引き出しに失敗しました",
        "economy_unavailable" => "いま引き出せません",
        "store_failed" => "保存に失敗しました",
        "nation_settings_unavailable" => "いま使えません",
        "unauthorized" => "ログインが必要です",
        _ => "失敗しました",
    }
    .to_string()
}

pub const TAX_RATE_PERCENT_STEPS: [i64; 7] = [0, 1, 2, 3, 5, 7, 10];
pub const ENTRY_FEE_STEPS: [i64; 7] = [0, 100, 500, 1000, 5000, 10000, 50000];
pub const EXIT_FEE_PERCENT_STEPS: [i64; 6] = [0, 5, 10, 20, 40, 80];
pub const TREASURY_WITHDRAW_STEPS: [i64; 6] = [100, 500, 1000, 5000, 10000, 50000];

const GB_BTN: &str = "min-height:38px;padding:4px 14px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:14px;cursor:pointer";
const GB_TAB: &str = "min-height:34px;padding:2px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";
const GB_TAB_ON: &str = "min-height:34px;padding:2px 12px;border-radius:10px;border:1px solid rgba(255,210,62,0.8);background:rgba(255,210,62,0.22);color:#fff;font-size:13px;cursor:pointer";
const GB_ROW: &str = "display:flex;gap:8px;align-items:center;padding:7px 0;border-bottom:1px solid rgba(255,255,255,0.08)";

pub fn mastery_dots(rank: i64) -> String {
    let r = rank.clamp(0, MASTERY_THRESHOLDS.len() as i64 - 1);
    format!(
        "<span style=\"letter-spacing:2px;font-size:11px\">{}<span style=\"opacity:0.3\">{}</span></span>",
        "●".repeat(r as usize),
        "●".repeat((MASTERY_THRESHOLDS.len() as i64 - 1 - r).max(0) as usize)
    )
}

pub struct GuildBoardCtx {
    pub invite_guild_id: Option<String>,
    pub player_x: f64,
    pub player_y: f64,
    pub fmt_datetime: String, // 戦争終了日時の表示（呼び出し側で整形）
}

pub fn guild_board_html(
    st: &GuildBoardState,
    nations: &NationsState,
    profile: Option<&PlayerProfile>,
    ctx: &GuildBoardCtx,
    fmt_hhmm: &dyn Fn(f64) -> String,
    fmt_datetime: &dyn Fn(f64) -> String,
) -> String {
    let mut h = String::new();
    let tabs: [(&str, &str); 7] = [
        ("requests", "依頼"),
        ("nation", "役職"),
        ("roles", "冒険役職"),
        ("board", "掲示"),
        ("war", "戦争"),
        ("goals", "目標"),
        ("settings", "設定"),
    ];
    let mut tab_html = String::new();
    for (id, label) in tabs {
        tab_html.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"gb-tab\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
            id,
            if st.tab == id { GB_TAB_ON } else { GB_TAB },
            label
        ));
    }
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-14px;margin:-14px -14px 0;padding:14px 14px 8px;background:rgba(10,12,20,0.98);display:flex;gap:8px;align-items:center;flex-wrap:wrap;z-index:2\">\
         <strong>ギルドボード</strong>{}<span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        tab_html, GB_TAB
    ));

    let me = nations.me.as_ref();
    let my_nation = me.and_then(|m| nations.nations.iter().find(|n| n.id == m.nation_id));

    match st.tab.as_str() {
        "requests" => {
            match &st.requests {
                None => h.push_str("<p style=\"font-size:13px;opacity:0.75\">読み込み中…</p>"),
                Some(data) => {
                    if !nations.logged_in {
                        h.push_str("<p style=\"font-size:13px\">ログインが必要</p><a href=\"/api/auth/discord/authorize?next=/games/worldbox\" style=\"display:inline-block;margin-top:8px;text-decoration:none\"><span style=\"display:inline-block;padding:6px 14px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff\">Discordでログイン</span></a>");
                    } else if me.is_none() {
                        h.push_str("<p style=\"font-size:13px\">国に所属していません</p><button type=\"button\" data-wb-act=\"gb-tab\" data-wb-arg=\"nation\" style=\"margin-top:8px\">役職を見る</button>");
                    } else {
                        let guild_name = jstr(data, "guildName");
                        let role = me.map(|m| m.role.as_str()).unwrap_or("citizen");
                        h.push_str(&format!(
                            "<p style=\"font-size:14px;margin:10px 0 6px\"><strong>{}</strong>　{}</p>",
                            esc(&guild_name),
                            role_label(role)
                        ));
                        let reqs = jarr(data, "requests");
                        if reqs.is_empty() {
                            h.push_str(
                                "<p style=\"font-size:13px;opacity:0.75\">依頼はありません</p>",
                            );
                        }
                        for r in reqs {
                            let rid = jstr(r, "id");
                            let item_id = jstr(r, "itemId");
                            let count = ji(r, "count");
                            let reward = ji(r, "reward");
                            let mine = jbool(r, "mine");
                            let have = profile
                                .map(|p| p.items.get(&item_id).copied().unwrap_or(0))
                                .unwrap_or(0);
                            h.push_str(&format!("<div style=\"{}\">", GB_ROW));
                            h.push_str(&slot_html(
                                &item_id,
                                Some(count),
                                Some(&reward.to_string()),
                                st.req_sel.as_deref() == Some(rid.as_str()),
                                false,
                                "gb-req-sel",
                                &rid,
                            ));
                            h.push_str(&format!(
                                "<span style=\"flex:1;font-size:12px;opacity:0.75\">{}</span>",
                                esc(&jstr(r, "posterName"))
                            ));
                            if mine {
                                h.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-req-cancel\" data-wb-arg=\"{}\" style=\"{}\">取消</button>",
                                    esc(&rid),
                                    GB_BTN
                                ));
                            } else {
                                h.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-req-fulfill\" data-wb-arg=\"{}\" style=\"{}\"{}>納品（所持 {}）</button>",
                                    esc(&rid),
                                    GB_BTN,
                                    if have < count { " disabled" } else { "" },
                                    have
                                ));
                            }
                            h.push_str("</div>");
                            if st.req_sel.as_deref() == Some(rid.as_str()) {
                                h.push_str(&format!(
                                    "<p style=\"font-size:13px;opacity:0.7;margin:4px 0\">報酬 {} ／ 所持 {}</p>",
                                    fmt_num(reward),
                                    have
                                ));
                            }
                        }
                        // 投稿フォーム。
                        h.push_str("<div style=\"border-top:1px solid rgba(255,255,255,0.12);margin-top:10px;padding-top:10px\">");
                        h.push_str("<div style=\"display:flex;flex-wrap:wrap;gap:8px;max-height:168px;overflow-y:auto;overscroll-behavior:contain\">");
                        for d in ITEMS.iter() {
                            h.push_str(&slot_html(
                                d.id,
                                None,
                                None,
                                st.form_item == d.id,
                                false,
                                "gb-form-item",
                                d.id,
                            ));
                        }
                        h.push_str("</div>");
                        let form_name = item_by_id(&st.form_item).map(|d| d.name).unwrap_or("");
                        h.push_str(&format!(
                            "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px;flex-wrap:wrap\"><span style=\"font-size:13px\">{}</span>\
                             <input data-wb-gb-req-count type=\"number\" min=\"1\" max=\"99\" value=\"1\" aria-label=\"個数\" style=\"width:64px;min-height:38px;padding:4px 8px;border-radius:8px;font-size:14px\" />\
                             <input data-wb-gb-req-reward type=\"number\" min=\"1\" value=\"100\" aria-label=\"報酬\" style=\"width:96px;min-height:38px;padding:4px 8px;border-radius:8px;font-size:14px\" />\
                             <button type=\"button\" data-wb-act=\"gb-req-post\" style=\"{}\">依頼を出す</button></div></div>",
                            esc(form_name),
                            GB_BTN
                        ));
                    }
                }
            }
            if let Some(m) = &st.req_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        "roles" => {
            let cur_role = profile.map(|p| p.role.clone()).unwrap_or_default();
            for r in ADVENTURE_ROLES {
                let rank = profile
                    .map(|p| crate::wb_roles::mastery_rank_of(p, r.id))
                    .unwrap_or(0);
                let cost = profile
                    .map(|p| crate::wb_roles::role_change_cost(p, r.id))
                    .unwrap_or(0);
                let current = cur_role == r.id;
                h.push_str(&format!(
                    "<div style=\"{};justify-content:space-between\"><span style=\"display:flex;gap:8px;align-items:flex-start\">\
                     <span style=\"width:26px;height:26px;border-radius:7px;font-size:14px;font-weight:700;border:1px solid rgba(255,255,255,0.35);background:{};display:inline-flex;align-items:center;justify-content:center\">{}</span>\
                     <span><strong>{}</strong> <span role=\"img\" aria-label=\"熟練ランク {}\">{}</span><br />\
                     <span style=\"font-size:11px;opacity:0.75;padding-left:34px;display:inline-block\">常時: {} ・ 専門: {}</span></span></span>\
                     <span style=\"display:flex;gap:8px;align-items:center\">{}{}</span></div>",
                    GB_ROW,
                    if current { "rgba(255,210,62,0.25)" } else { "rgba(255,255,255,0.08)" },
                    esc(r.symbol),
                    esc(r.name),
                    rank,
                    mastery_dots(rank),
                    esc(r.passive_name),
                    esc(r.specialty_name),
                    if cost > 0 {
                        format!("<span style=\"font-size:12px;opacity:0.8\">{}</span>", fmt_num(cost))
                    } else {
                        String::new()
                    },
                    if current {
                        format!("<button type=\"button\" style=\"{}\" disabled>選択中</button>", GB_TAB_ON)
                    } else {
                        format!(
                            "<button type=\"button\" data-wb-act=\"gb-role-set\" data-wb-arg=\"{}\" style=\"{}\"{}>選ぶ</button>",
                            r.id,
                            GB_TAB,
                            if profile.is_none() { " disabled" } else { "" }
                        )
                    }
                ));
            }
            if let Some(m) = &st.role_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        "board" => {
            if st.board_posts.is_empty() {
                h.push_str("<p style=\"font-size:13px;opacity:0.75\">まだ投稿がない</p>");
            } else {
                h.push_str("<div style=\"display:flex;flex-direction:column;gap:4px;max-height:220px;overflow-y:auto\">");
                for p in st.board_posts.iter().rev() {
                    let at = jnum(p, "at").or_else(|| jnum(p, "ts")).unwrap_or(0.0);
                    h.push_str(&format!(
                        "<p style=\"margin:0;font-size:13px\"><strong>{}</strong>{} <span style=\"font-size:11px;opacity:0.6\">{}</span> {}</p>",
                        esc(&jstr(p, "name")),
                        if jstr(p, "source") == "discord" {
                            "<span style=\"font-size:10px;padding:1px 5px;border-radius:6px;border:1px solid rgba(255,255,255,0.35)\">Discord</span>"
                        } else {
                            ""
                        },
                        fmt_hhmm(at),
                        esc(&jstr(p, "text"))
                    ));
                }
                h.push_str("</div>");
            }
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;margin-top:10px\"><input data-wb-gb-board-text type=\"text\" maxlength=\"120\" placeholder=\"ユニオンへ投稿\" style=\"flex:1;min-height:38px;padding:4px 8px;border-radius:8px;font-size:14px\" />\
                 <button type=\"button\" data-wb-act=\"gb-board-send\" style=\"{}\">送る</button></div>",
                GB_BTN
            ));
            // Discord 連携。
            match &st.union_settings {
                None => {
                    h.push_str("<p style=\"font-size:13px;opacity:0.75;margin-top:12px\">Discord側の準備待ち</p>");
                }
                Some(us) => {
                    let settings = us.get("settings").cloned().unwrap_or(Value::Null);
                    let mode = jstr(&settings, "mode");
                    let directory = us.get("directory").filter(|v| !v.is_null()).cloned();
                    match &directory {
                        None => {
                            h.push_str("<p style=\"font-size:13px;opacity:0.75;margin-top:12px\">Discord側の準備待ち</p>");
                        }
                        Some(dir) => {
                            let mode_label = match mode.as_str() {
                                "global" => "グローバルチャット".to_string(),
                                "channel" => {
                                    let cid = jstr(&settings, "channelId");
                                    jarr(dir, "channels")
                                        .iter()
                                        .find(|c| jstr(c, "id") == cid)
                                        .map(|c| jstr(c, "name"))
                                        .unwrap_or_else(|| "専用チャンネル".to_string())
                                }
                                _ => "連携なし".to_string(),
                            };
                            h.push_str(&format!(
                                "<p style=\"font-size:13px;margin:12px 0 6px\">現在: {}</p>",
                                esc(&mode_label)
                            ));
                            let role = me.map(|m| m.role.as_str()).unwrap_or("");
                            if role == "king" || role == "minister" {
                                let global_id = jstr(dir, "globalChatChannelId");
                                h.push_str("<div style=\"display:flex;gap:8px;flex-wrap:wrap\">");
                                h.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-union-mode\" data-wb-arg=\"global\" style=\"{}\"{}>グローバルチャット</button>",
                                    GB_TAB,
                                    if global_id.is_empty() { " disabled" } else { "" }
                                ));
                                h.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-union-pick\" style=\"{}\">専用チャンネル</button>",
                                    GB_TAB
                                ));
                                h.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-union-mode\" data-wb-arg=\"none\" style=\"{}\">連携なし</button>",
                                    GB_TAB
                                ));
                                if mode != "none" && !mode.is_empty() {
                                    let events = jbool(&settings, "events");
                                    h.push_str(&format!(
                                        "<button type=\"button\" data-wb-act=\"gb-union-events\" style=\"{}\">イベント通知 {}</button>",
                                        GB_TAB,
                                        if events { "ON" } else { "OFF" }
                                    ));
                                }
                                h.push_str("</div>");
                                if st.picking_channel {
                                    h.push_str("<div style=\"display:flex;gap:8px;flex-wrap:wrap;max-height:160px;overflow-y:auto;margin-top:8px\">");
                                    let cur = jstr(&settings, "channelId");
                                    for c in jarr(dir, "channels") {
                                        let cid = jstr(c, "id");
                                        h.push_str(&format!(
                                            "<button type=\"button\" data-wb-act=\"gb-union-channel\" data-wb-arg=\"{}\" style=\"{}\">#{}</button>",
                                            esc(&cid),
                                            if cid == cur { GB_TAB_ON } else { GB_TAB },
                                            esc(&jstr(c, "name"))
                                        ));
                                    }
                                    h.push_str("</div>");
                                }
                            }
                        }
                    }
                }
            }
            if let Some(m) = &st.board_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        "war" => {
            match &st.war {
                None => h.push_str("<p style=\"font-size:13px;opacity:0.75\">読み込み中…</p>"),
                Some(w) => {
                    if !nations.logged_in {
                        h.push_str("<p style=\"font-size:13px\">ログインが必要</p>");
                    } else {
                        let my_id = me.map(|m| m.nation_id.clone()).unwrap_or_default();
                        let my_war = jarr(w, "wars").iter().find(|x| {
                            jstr(x, "status") == "active"
                                && (jstr(x, "attackerId") == my_id
                                    || jstr(x, "defenderId") == my_id)
                        });
                        match my_war {
                            Some(war) => {
                                let hp = ji(war, "markHp");
                                let max = ji(war, "markMax").max(1);
                                let pct = (hp as f64 / max as f64 * 100.0).clamp(0.0, 100.0);
                                h.push_str(&format!(
                                    "<p style=\"font-size:14px;margin:10px 0 4px\"><strong>{} → {}</strong></p>\
                                     <p style=\"font-size:12px;margin:0 0 6px\">{}まで</p>\
                                     <div style=\"height:10px;border-radius:5px;background:rgba(255,255,255,0.12);overflow:hidden\"><div style=\"height:100%;width:{:.1}%;background:#e5484d\"></div></div>\
                                     <p style=\"font-size:13px;margin:6px 0\">マーク {}/{}</p>",
                                    esc(&jstr(war, "attackerName")),
                                    esc(&jstr(war, "defenderName")),
                                    fmt_datetime(jnum(war, "endsAt").unwrap_or(0.0)),
                                    pct,
                                    hp,
                                    max
                                ));
                                if jstr(war, "attackerId") == my_id {
                                    h.push_str(&format!(
                                        "<button type=\"button\" data-wb-act=\"gb-war-attack\" data-wb-arg=\"{}\" style=\"{}\">攻撃する</button>",
                                        esc(&jstr(war, "id")),
                                        GB_BTN
                                    ));
                                } else {
                                    h.push_str(&format!(
                                        "<button type=\"button\" data-wb-act=\"gb-war-repair\" data-wb-arg=\"{}\" style=\"{}\">修復する</button>",
                                        esc(&jstr(war, "id")),
                                        GB_BTN
                                    ));
                                }
                            }
                            None => {
                                h.push_str("<p style=\"font-size:13px\">戦争中ではない</p>");
                                let can_declare = me
                                    .map(|m| m.role == "king" || m.role == "minister")
                                    .unwrap_or(false);
                                if can_declare {
                                    let mut opts =
                                        String::from("<option value=\"\">相手の国</option>");
                                    for n in &nations.nations {
                                        if n.id == my_id {
                                            continue;
                                        }
                                        opts.push_str(&format!(
                                            "<option value=\"{}\" style=\"color:#000\">{}</option>",
                                            esc(&n.id),
                                            esc(&n.name)
                                        ));
                                    }
                                    h.push_str(&format!(
                                        "<div style=\"display:flex;gap:8px;margin-top:8px\"><select data-wb-gb-war-target style=\"min-height:38px;border-radius:8px\">{}</select>\
                                         <button type=\"button\" data-wb-act=\"gb-war-declare\" style=\"{}\">宣言する</button></div>",
                                        opts, GB_BTN
                                    ));
                                }
                            }
                        }
                        h.push_str("<p style=\"font-size:13px;font-weight:700;margin:14px 0 6px\">繁栄ランキング</p>");
                        let ranking = jarr(w, "ranking");
                        if ranking.is_empty() {
                            h.push_str(
                                "<p style=\"font-size:13px;opacity:0.75\">まだ国はありません</p>",
                            );
                        }
                        for r in ranking {
                            h.push_str(&format!(
                                "<div style=\"{}\"><span style=\"width:18px\">{}</span><span style=\"width:12px;height:12px;border-radius:3px;background:{}\"></span><strong>{}</strong><span style=\"flex:1\"></span><span style=\"font-size:13px\">{}人 ・ 繁栄度 {}</span></div>",
                                GB_ROW,
                                ji(r, "rank"),
                                esc(&jstr(r, "color")),
                                esc(&jstr(r, "name")),
                                ji(r, "members"),
                                ji(r, "prosperity")
                            ));
                        }
                        for hist in jarr(w, "history").iter().take(5) {
                            h.push_str(&format!(
                                "<p style=\"font-size:12px;opacity:0.8;margin:4px 0\">{} → {} ・ {}</p>",
                                esc(&jstr(hist, "attackerName")),
                                esc(&jstr(hist, "defenderName")),
                                if jstr(hist, "outcome") == "attacker_win" {
                                    "攻め落とした"
                                } else {
                                    "引き分け"
                                }
                            ));
                        }
                    }
                }
            }
            if let Some(m) = &st.war_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        "goals" => match &st.goals {
            None => h.push_str("<p style=\"font-size:13px;opacity:0.75\">読み込み中…</p>"),
            Some(g) => {
                if g.get("guildId").map(|v| v.is_null()).unwrap_or(true) {
                    h.push_str("<p style=\"font-size:13px\">国に所属していません</p><button type=\"button\" data-wb-act=\"gb-tab\" data-wb-arg=\"nation\" style=\"margin-top:8px\">役職を見る</button>");
                } else {
                    h.push_str(&format!(
                            "<p style=\"margin:10px 0 6px\"><span style=\"font-size:14px\"><strong>{}</strong></span> <span style=\"font-size:12px;opacity:0.7\">{}</span> <span style=\"color:#ffd75e;font-size:12px;font-weight:700\">累計達成: {}回</span></p>",
                            esc(&jstr(g, "guildName")),
                            esc(&jstr(g, "week")),
                            ji(g, "totalCompleted")
                        ));
                    for goal in jarr(g, "goals") {
                        let current = ji(goal, "current");
                        let target = ji(goal, "target").max(1);
                        let done = !goal.get("completedAt").map(|v| v.is_null()).unwrap_or(true)
                            || current >= target;
                        let pct =
                            ((current as f64 / target as f64 * 100.0).round() as i64).min(100);
                        h.push_str(&format!(
                                "<div style=\"padding:7px 0;border-bottom:1px solid rgba(255,255,255,0.08)\">\
                                 <div style=\"display:flex;gap:8px\"><span style=\"flex:1;{}\">{}</span><span style=\"font-size:13px\">{}</span></div>\
                                 <div style=\"height:6px;border-radius:99px;background:rgba(255,255,255,0.12);margin-top:5px;overflow:hidden\"><div style=\"height:100%;width:{}%;background:{}\"></div></div></div>",
                                if done { "color:#46a758" } else { "" },
                                esc(&jstr(goal, "name")),
                                if done {
                                    "達成済み".to_string()
                                } else {
                                    format!("{} / {}", current, target)
                                },
                                pct,
                                if done { "#46a758" } else { "#ffd23e" }
                            ));
                    }
                }
            }
        },
        "settings" => {
            match &st.settings {
                None => h.push_str("<p style=\"font-size:13px;opacity:0.75\">読み込み中…</p>"),
                Some(ns) => {
                    if ns.get("guildId").map(|v| v.is_null()).unwrap_or(true) {
                        h.push_str("<p style=\"font-size:13px\">国に所属していません</p><button type=\"button\" data-wb-act=\"gb-tab\" data-wb-arg=\"nation\" style=\"margin-top:8px\">役職を見る</button>");
                    } else {
                        let role = jstr(ns, "role");
                        let is_king = role == "king";
                        let color = nations
                            .nations
                            .iter()
                            .find(|n| n.id == jstr(ns, "guildId"))
                            .map(|n| n.color.clone())
                            .unwrap_or_default();
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"width:12px;height:12px;border-radius:3px;background:{}\"></span><strong>{}</strong><span>{}</span></div>",
                            GB_ROW,
                            esc(&color),
                            esc(&jstr(ns, "guildName")),
                            role_label(&role)
                        ));
                        let tax_pct = (jnum(ns, "taxRate").unwrap_or(0.0) * 100.0).round() as i64;
                        let mut tax_html = String::new();
                        if is_king {
                            for p in TAX_RATE_PERCENT_STEPS {
                                tax_html.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-set-tax\" data-wb-arg=\"{}\" style=\"{}\">{}%</button>",
                                    p,
                                    if p == tax_pct { GB_TAB_ON } else { GB_TAB },
                                    p
                                ));
                            }
                        } else {
                            tax_html = format!("{}%", tax_pct);
                        }
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">税率</span><span style=\"display:flex;gap:6px;flex-wrap:wrap;font-size:14px\">{}</span></div>",
                            GB_ROW, tax_html
                        ));
                        let entry_fee = ji(ns, "entryFee");
                        let mut fee_html = String::new();
                        if is_king {
                            for f in ENTRY_FEE_STEPS {
                                fee_html.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-set-entry-fee\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                                    f,
                                    if f == entry_fee { GB_TAB_ON } else { GB_TAB },
                                    if f == 0 { "無料".to_string() } else { fmt_num(f) }
                                ));
                            }
                        } else {
                            fee_html = fmt_num(entry_fee);
                        }
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">入国料</span><span style=\"display:flex;gap:6px;flex-wrap:wrap;font-size:14px\">{}</span></div>",
                            GB_ROW, fee_html
                        ));
                        let exit_pct =
                            (jnum(ns, "exitFeeRate").unwrap_or(0.0) * 100.0).round() as i64;
                        let mut exit_html = String::new();
                        if is_king {
                            for p in EXIT_FEE_PERCENT_STEPS {
                                exit_html.push_str(&format!(
                                    "<button type=\"button\" data-wb-act=\"gb-set-exit-fee\" data-wb-arg=\"{}\" style=\"{}\">{}%</button>",
                                    p,
                                    if p == exit_pct { GB_TAB_ON } else { GB_TAB },
                                    p
                                ));
                            }
                        } else {
                            exit_html = format!("{}%", exit_pct);
                        }
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">出金料</span><span style=\"display:flex;gap:6px;flex-wrap:wrap;font-size:14px\">{}</span></div>",
                            GB_ROW, exit_html
                        ));
                        let visibility = jstr(ns, "visibility");
                        let vis_html = if is_king {
                            format!(
                                "<button type=\"button\" data-wb-act=\"gb-set-visibility\" data-wb-arg=\"public\" style=\"{}\">公開</button><button type=\"button\" data-wb-act=\"gb-set-visibility\" data-wb-arg=\"private\" style=\"{}\">非公開</button>",
                                if visibility != "private" { GB_TAB_ON } else { GB_TAB },
                                if visibility == "private" { GB_TAB_ON } else { GB_TAB }
                            )
                        } else if visibility == "private" {
                            "非公開".to_string()
                        } else {
                            "公開".to_string()
                        };
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">公開</span><span style=\"display:flex;gap:6px;font-size:14px\">{}</span></div>",
                            GB_ROW, vis_html
                        ));
                        let treasury = ji(ns, "treasury");
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">国庫</span><span style=\"font-size:14px\">{}</span></div>",
                            GB_ROW,
                            fmt_num(treasury)
                        ));
                        if is_king && treasury > 0 {
                            let mut w = String::new();
                            for a in TREASURY_WITHDRAW_STEPS {
                                if a <= treasury {
                                    w.push_str(&format!(
                                        "<button type=\"button\" data-wb-act=\"gb-withdraw\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                                        a,
                                        GB_TAB,
                                        fmt_num(a)
                                    ));
                                }
                            }
                            w.push_str(&format!(
                                "<button type=\"button\" data-wb-act=\"gb-withdraw\" data-wb-arg=\"{}\" style=\"{}\">全額</button>",
                                treasury, GB_TAB
                            ));
                            h.push_str(&format!(
                                "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">引き出し</span><span style=\"display:flex;gap:6px;flex-wrap:wrap\">{}</span></div>",
                                GB_ROW, w
                            ));
                        }
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">税収</span><span style=\"font-size:14px\">{}</span></div>",
                            GB_ROW,
                            fmt_num(ji(ns, "taxCollected"))
                        ));
                        h.push_str(&format!(
                            "<div style=\"{}\"><span style=\"font-size:13px;opacity:0.8;width:70px\">手数料収入</span><span style=\"font-size:14px\">{}</span></div>",
                            GB_ROW,
                            fmt_num(ji(ns, "feesCollected"))
                        ));
                        h.push_str("<p style=\"font-size:13px;font-weight:700;margin:14px 0 4px\">大臣</p>");
                        for m in jarr(ns, "members") {
                            if jstr(m, "role") == "king" {
                                continue;
                            }
                            let appointed = jbool(m, "appointed");
                            h.push_str(&format!(
                                "<div style=\"{}\"><span style=\"font-size:14px\">{}</span>{}{}<span style=\"font-size:12px\">{}</span><span style=\"flex:1\"></span>{}</div>",
                                GB_ROW,
                                esc(&jstr(m, "name")),
                                if appointed {
                                    "<span style=\"font-size:11px;padding:1px 6px;border-radius:6px;border:1px solid rgba(255,210,62,0.7);color:#ffd23e\">任命</span>"
                                } else {
                                    ""
                                },
                                if jbool(m, "discordMinister") {
                                    "<span style=\"font-size:11px;padding:1px 6px;border-radius:6px;border:1px solid rgba(255,255,255,0.35);opacity:0.85\">Discord</span>"
                                } else {
                                    ""
                                },
                                role_label(&jstr(m, "role")),
                                if is_king {
                                    format!(
                                        "<button type=\"button\" data-wb-act=\"gb-set-minister\" data-wb-arg=\"{}\" data-wb-arg2=\"{}\" style=\"{}\">{}</button>",
                                        esc(&jstr(m, "key")),
                                        if appointed { "0" } else { "1" },
                                        GB_TAB,
                                        if appointed { "解除" } else { "大臣にする" }
                                    )
                                } else {
                                    String::new()
                                }
                            ));
                        }
                    }
                }
            }
            if let Some(m) = &st.settings_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        "nation" => {
            match (me, my_nation) {
                (Some(m), Some(n)) => {
                    h.push_str(&format!(
                        "<div style=\"{}\"><span style=\"width:12px;height:12px;border-radius:3px;background:{}\"></span><strong>{}</strong><span>{}</span><span style=\"font-size:13px\">国民 {}人</span><span style=\"font-size:13px\">繁栄度 {}</span></div>\
                         <div style=\"display:flex;gap:8px;margin-top:10px\">\
                         <button type=\"button\" data-wb-act=\"gb-nation-invite\" style=\"{}\">招待リンク</button>\
                         <button type=\"button\" data-wb-act=\"gb-nation-leave\" style=\"{}\">{}</button></div>",
                        GB_ROW,
                        esc(&n.color),
                        esc(&n.name),
                        role_label(&m.role),
                        n.members,
                        n.prosperity,
                        GB_BTN,
                        GB_BTN,
                        if m.role == "king" && n.members <= 1 { "解散" } else { "離脱" }
                    ));
                }
                _ => {
                    if nations.guilds_scope_required {
                        h.push_str("<p style=\"font-size:13px\">サーバー一覧の取得に再ログインが必要</p><a href=\"/api/auth/discord/authorize?next=/games/worldbox\" style=\"display:inline-block;margin-top:8px;text-decoration:none\"><span style=\"display:inline-block;padding:6px 14px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff\">Discordで再ログイン</span></a>");
                    }
                    let foundable: Vec<_> = nations
                        .my_guilds
                        .iter()
                        .filter(|g| g.owner && !g.has_nation)
                        .collect();
                    if !foundable.is_empty() {
                        h.push_str("<p style=\"font-size:13px;font-weight:700;margin:12px 0 4px\">建国できるサーバー</p>");
                        for g in foundable {
                            h.push_str(&format!(
                                "<div style=\"{}\"><span style=\"flex:1\">{}</span><button type=\"button\" data-wb-act=\"gb-nation-found\" data-wb-arg=\"{}\" style=\"{}\">建国</button></div>",
                                GB_ROW,
                                esc(&g.name),
                                esc(&g.guild_id),
                                GB_BTN
                            ));
                        }
                    }
                    let mut joinable: Vec<_> =
                        nations.my_guilds.iter().filter(|g| g.has_nation).collect();
                    joinable.sort_by_key(|g| {
                        if ctx.invite_guild_id.as_deref() == Some(g.guild_id.as_str()) {
                            0
                        } else {
                            1
                        }
                    });
                    if !joinable.is_empty() {
                        h.push_str("<p style=\"font-size:13px;font-weight:700;margin:12px 0 4px\">国があるサーバー</p>");
                        for g in joinable {
                            let nation = nations.nations.iter().find(|n| n.id == g.guild_id);
                            let invited =
                                ctx.invite_guild_id.as_deref() == Some(g.guild_id.as_str());
                            h.push_str(&format!(
                                "<div style=\"{}{}\"><span style=\"width:12px;height:12px;border-radius:3px;background:{}\"></span><strong>{}</strong><span style=\"font-size:13px\">{}{}</span>{}<span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"gb-nation-join\" data-wb-arg=\"{}\" style=\"{}\">参加</button></div>",
                                GB_ROW,
                                if invited { ";border:1px solid #e8c85a;border-radius:8px;padding:4px 6px" } else { "" },
                                nation.map(|n| n.color.as_str()).unwrap_or(""),
                                esc(&g.name),
                                role_label(&g.my_role),
                                nation.map(|n| format!(" ・ {}人", n.members)).unwrap_or_default(),
                                if g.entry_fee > 0 {
                                    format!("<span style=\"font-size:13px\">入国料 {}</span>", fmt_num(g.entry_fee))
                                } else {
                                    String::new()
                                },
                                esc(&g.guild_id),
                                GB_BTN
                            ));
                        }
                    }
                    let mut others: Vec<_> = nations
                        .nations
                        .iter()
                        .filter(|n| !nations.my_guilds.iter().any(|g| g.guild_id == n.id))
                        .collect();
                    others.sort_by_key(|n| std::cmp::Reverse(n.prosperity));
                    for n in others {
                        let dist = (((n.capital.0 as f64 + 0.5 - ctx.player_x).powi(2)
                            + (n.capital.1 as f64 + 0.5 - ctx.player_y).powi(2))
                        .sqrt())
                        .round() as i64;
                        h.push_str(&format!(
                            "<div style=\"{};opacity:0.55\"><span style=\"width:12px;height:12px;border-radius:3px;background:{}\"></span><span>{}</span><span style=\"font-size:13px\">{}人 ・ 繁栄度 {} ・ {}タイル</span><span style=\"flex:1\"></span>{}</div>",
                            GB_ROW,
                            esc(&n.color),
                            esc(&n.name),
                            n.members,
                            n.prosperity,
                            dist,
                            if nations.logged_in {
                                format!("<button type=\"button\" style=\"{}\" disabled>参加</button>", GB_BTN)
                            } else {
                                String::new()
                            }
                        ));
                    }
                    if nations.nations.is_empty() && nations.my_guilds.is_empty() {
                        h.push_str(
                            "<p style=\"font-size:13px;opacity:0.75\">まだ国はありません</p>",
                        );
                    }
                    if !nations.logged_in {
                        h.push_str("<p style=\"font-size:13px;opacity:0.75;margin-top:8px\">建国・参加はログイン後</p>");
                    }
                }
            }
            if let Some(m) = &st.nation_msg {
                h.push_str(&format!(
                    "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
                    esc(m)
                ));
            }
        }
        _ => {}
    }
    let _ = ctx.fmt_datetime;
    h
}

// ---------------------------------------------------------------------------
// 取引（WorldBoxTradePanel.tsx）
// ---------------------------------------------------------------------------

pub const TRADE_MAX_DISTINCT_ITEMS: usize = 10;
pub const TRADE_MAX_ITEM_COUNT: i64 = 99;
pub const TRADE_MAX_COINS: i64 = 1_000_000;

pub struct TradeState {
    pub trade: Option<Value>,
    pub balance: Option<i64>,
    pub draft_items: Vec<(String, i64)>,
    pub draft_coins_text: String,
    pub sel_partner: Option<String>,
    pub sel_mine: Option<String>,
    pub sel_hand: Option<String>,
    pub msg: Option<String>,
    pub busy: bool,
}

impl Default for TradeState {
    fn default() -> Self {
        TradeState {
            trade: None,
            balance: None,
            draft_items: Vec::new(),
            draft_coins_text: "0".to_string(),
            sel_partner: None,
            sel_mine: None,
            sel_hand: None,
            msg: None,
            busy: false,
        }
    }
}

pub fn trade_error_label(code: &str) -> String {
    match code {
        "target_not_near" => "相手が近くにいない",
        "already_trading" => "取引中",
        "target_busy" => "相手が取引中",
        "not_enough_items" => "アイテム不足",
        "insufficient_balance" => "コイン不足",
        "discord_required" => "Discord ログインが必要",
        "economy_unavailable" => "コイン機能停止中",
        "economy_pending" => "決済処理中",
        "economy_failed" => "決済失敗",
        "not_ready" => "準備未完了",
        "trade_closed" => "取引終了",
        "trade_not_found" => "取引なし",
        "invalid_offer" => "提示が不正",
        "not_open" => "開始待ち",
        _ => "失敗",
    }
    .to_string()
}

pub fn offer_state_label(confirmed: bool, ready: bool) -> &'static str {
    if confirmed {
        "確定済"
    } else if ready {
        "準備OK"
    } else {
        "調整中"
    }
}

pub fn offer_items(offer: &Value) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    if let Some(obj) = offer.get("items").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            let c = v.as_i64().unwrap_or(0);
            if c > 0 {
                out.push((k.clone(), c));
            }
        }
    }
    out
}

pub fn trade_side(trade: &Value, key: &str) -> Value {
    let self_side = jstr(trade, "selfSide");
    let mine_key = if self_side == "a" { "a" } else { "b" };
    let want = if key == "self" {
        mine_key
    } else if mine_key == "a" {
        "b"
    } else {
        "a"
    };
    // サーバー応答は self/partner 要約を持つ形（trade.ts の TradeClientView）。
    if trade.get(key).is_some() {
        return trade.get(key).cloned().unwrap_or(Value::Null);
    }
    trade.get(want).cloned().unwrap_or(Value::Null)
}

const TR_BTN: &str = "min-height:34px;padding:4px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.09);color:#fff;font-size:13px;cursor:pointer";
const TR_PRIMARY: &str = "min-height:34px;padding:4px 10px;border-radius:8px;border:1px solid rgba(255,210,62,0.8);background:rgba(255,210,62,0.22);color:#fff;font-size:13px;font-weight:700;cursor:pointer";
const TR_BOX: &str = "margin-top:8px;padding:8px 10px;border-radius:10px;border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04)";

pub fn trade_html(st: &TradeState, profile: Option<&PlayerProfile>) -> String {
    let mut h = String::new();
    let trade = st.trade.clone().unwrap_or(Value::Null);
    let partner = trade_side(&trade, "partner");
    let partner_name = jstr(&partner, "name");
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-12px;margin:-12px -14px 0;padding:12px 14px 8px;background:rgba(12,15,22,0.98);border-bottom:1px solid rgba(255,255,255,0.12);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:15px\">取引</strong><span style=\"font-size:13px;opacity:0.85\">{}</span><span style=\"flex:1\"></span>{}\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        esc(&partner_name),
        match st.balance {
            Some(b) => format!("<span style=\"font-size:12px;color:#ffd75e\">{} C</span>", fmt_num(b)),
            None => String::new(),
        },
        TR_BTN
    ));
    if st.trade.is_none() {
        h.push_str("<p style=\"font-size:13px;opacity:0.75\">取引なし</p>");
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button>",
            TR_BTN
        ));
        return h;
    }
    let status = jstr(&trade, "status");
    let self_side = jstr(&trade, "selfSide");
    let self_summary = trade_side(&trade, "self");
    let self_offer = self_summary.get("offer").cloned().unwrap_or(Value::Null);
    let partner_offer = partner.get("offer").cloned().unwrap_or(Value::Null);
    let tid = jstr(&trade, "id");

    if status == "pending" {
        if self_side == "a" {
            h.push_str(&format!(
                "<p style=\"font-size:13px\">{} 応答待ち</p><button type=\"button\" data-wb-act=\"trade-cancel\" data-wb-arg=\"{}\" style=\"{}\">取消</button>",
                esc(&partner_name),
                esc(&tid),
                TR_BTN
            ));
        } else {
            h.push_str(&format!(
                "<p style=\"font-size:13px\">{} から申込</p><div style=\"display:flex;gap:8px\">\
                 <button type=\"button\" data-wb-act=\"trade-accept\" data-wb-arg=\"{}\" style=\"{}\">受ける</button>\
                 <button type=\"button\" data-wb-act=\"trade-decline\" data-wb-arg=\"{}\" style=\"{}\">断る</button></div>",
                esc(&partner_name),
                esc(&tid),
                TR_PRIMARY,
                esc(&tid),
                TR_BTN
            ));
        }
        if let Some(m) = &st.msg {
            h.push_str(&format!(
                "<p style=\"font-size:13px;color:#ffd75e;margin:10px 0 0\">{}</p>",
                esc(m)
            ));
        }
        return h;
    }

    let is_open = status == "open";
    // 相手ボックス。
    let p_ready = jbool(&partner_offer, "ready");
    let p_confirmed = jbool(&partner_offer, "confirmed");
    h.push_str(&format!("<div style=\"{}\">", TR_BOX));
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>{}</strong><span style=\"font-size:12px;color:{}\">{}</span><span style=\"flex:1\"></span><span style=\"color:#ffd75e;font-weight:700\">{} C</span></div>",
        esc(&partner_name),
        if p_ready { "#8ce08a" } else { "#bbb" },
        offer_state_label(p_confirmed, p_ready),
        fmt_num(ji(&partner_offer, "coins"))
    ));
    let p_items = offer_items(&partner_offer);
    if p_items.is_empty() {
        h.push_str("<p style=\"font-size:12px;opacity:0.65;margin:6px 0 0\">アイテムなし</p>");
    } else {
        h.push_str(grid_open());
        for (id, c) in &p_items {
            h.push_str(&slot_html(
                id,
                Some(*c),
                None,
                st.sel_partner.as_deref() == Some(id.as_str()),
                false,
                "trade-sel-partner",
                id,
            ));
        }
        h.push_str("</div>");
        if let Some(id) = &st.sel_partner {
            if p_items.iter().any(|(i, _)| i == id) {
                h.push_str(&annotation_html(id));
            }
        }
    }
    h.push_str("</div>");

    // 自分ボックス。
    let s_ready = jbool(&self_offer, "ready");
    let s_confirmed = jbool(&self_offer, "confirmed");
    let draft_coins: i64 = st
        .draft_coins_text
        .trim()
        .parse::<f64>()
        .map(|v| v.floor() as i64)
        .unwrap_or(0)
        .clamp(0, TRADE_MAX_COINS);
    h.push_str(&format!("<div style=\"{}\">", TR_BOX));
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>あなた</strong><span style=\"font-size:12px;color:{}\">{}</span><span style=\"flex:1\"></span><span style=\"color:#ffd75e;font-weight:700\">{} C</span></div>",
        if s_ready { "#8ce08a" } else { "#bbb" },
        offer_state_label(s_confirmed, s_ready),
        fmt_num(draft_coins)
    ));
    if st.draft_items.is_empty() {
        h.push_str("<p style=\"font-size:12px;opacity:0.65;margin:6px 0 0\">アイテムなし</p>");
    } else {
        h.push_str(grid_open());
        for (id, c) in &st.draft_items {
            h.push_str(&slot_html(
                id,
                Some(*c),
                None,
                st.sel_mine.as_deref() == Some(id.as_str()),
                false,
                "trade-sel-mine",
                id,
            ));
        }
        h.push_str("</div>");
        if let Some(id) = &st.sel_mine {
            if st.draft_items.iter().any(|(i, _)| i == id) {
                h.push_str(&annotation_html(id));
                if is_open {
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:6px;margin-top:8px\">\
                         <button type=\"button\" data-wb-act=\"trade-adj\" data-wb-arg=\"{}|-1\" style=\"{}\">-1</button>\
                         <button type=\"button\" data-wb-act=\"trade-adj\" data-wb-arg=\"{}|-5\" style=\"{}\">-5</button>\
                         <button type=\"button\" data-wb-act=\"trade-adj\" data-wb-arg=\"{}|1\" style=\"{}\">+1</button>\
                         <button type=\"button\" data-wb-act=\"trade-remove\" data-wb-arg=\"{}\" style=\"{}\">はずす</button></div>",
                        id, TR_BTN, id, TR_BTN, id, TR_BTN, id, TR_BTN
                    ));
                }
            }
        }
    }
    h.push_str("</div>");

    // コイン行＋手持ち（open のみ）。
    let server_items = offer_items(&self_offer);
    let dirty = is_open
        && (server_items != {
            let mut v = st.draft_items.clone();
            v.retain(|(_, c)| *c > 0);
            v.sort();
            let mut s = server_items.clone();
            s.sort();
            s
        } || draft_coins != ji(&self_offer, "coins"));
    if is_open {
        h.push_str(&format!(
            "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px;flex-wrap:wrap\">\
             <input data-wb-trade-coins type=\"text\" inputmode=\"numeric\" value=\"{}\" style=\"width:96px;min-height:34px;padding:4px 8px;border-radius:8px\" />\
             <button type=\"button\" data-wb-act=\"trade-coins-add\" data-wb-arg=\"100\" style=\"{}\">+100</button>\
             <button type=\"button\" data-wb-act=\"trade-coins-add\" data-wb-arg=\"1000\" style=\"{}\">+1000</button>\
             <button type=\"button\" data-wb-act=\"trade-coins-add\" data-wb-arg=\"0\" style=\"{}\">0</button>\
             <button type=\"button\" data-wb-act=\"trade-apply\" style=\"{}\"{}>提示反映</button></div>",
            esc(&st.draft_coins_text),
            TR_BTN,
            TR_BTN,
            TR_BTN,
            if dirty { TR_PRIMARY } else { TR_BTN },
            if st.busy { " disabled" } else { "" }
        ));
        h.push_str(&format!("<div style=\"{}\">", TR_BOX));
        h.push_str("<p style=\"font-size:12px;opacity:0.85;margin:0 0 6px\">手持ち</p>");
        let owned = profile.map(|p| owned_items(&p.items)).unwrap_or_default();
        if owned.is_empty() {
            h.push_str("<p style=\"font-size:12px;opacity:0.65;margin:0\">なし</p>");
        } else {
            h.push_str(grid_open());
            for (id, c) in &owned {
                h.push_str(&slot_html(
                    id,
                    Some(*c),
                    None,
                    st.sel_hand.as_deref() == Some(*id),
                    false,
                    "trade-sel-hand",
                    id,
                ));
            }
            h.push_str("</div>");
            if let Some(id) = &st.sel_hand {
                if owned.iter().any(|(i, _)| i == id) {
                    h.push_str(&annotation_html(id));
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:6px;margin-top:8px\">\
                         <button type=\"button\" data-wb-act=\"trade-add\" data-wb-arg=\"{}|1\" style=\"{}\">+1</button>\
                         <button type=\"button\" data-wb-act=\"trade-add\" data-wb-arg=\"{}|5\" style=\"{}\">+5</button>\
                         <button type=\"button\" data-wb-act=\"trade-add-max\" data-wb-arg=\"{}\" style=\"{}\">最大</button></div>",
                        id, TR_BTN, id, TR_BTN, id, TR_BTN
                    ));
                }
            }
        }
        h.push_str("</div>");
    }

    // 下部ボタン行。
    h.push_str("<div style=\"display:flex;gap:8px;margin-top:12px;flex-wrap:wrap\">");
    if is_open {
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"trade-ready\" style=\"{}\"{}>{}</button>",
            if s_ready { TR_BTN } else { TR_PRIMARY },
            if dirty || st.busy { " disabled" } else { "" },
            if s_ready {
                "準備解除"
            } else {
                "準備完了"
            }
        ));
        if s_ready && p_ready && !s_confirmed && !dirty {
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"trade-confirm\" style=\"{}\">取引確定</button>",
                TR_PRIMARY
            ));
        }
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"trade-cancel\" data-wb-arg=\"{}\" style=\"{}\">中止</button>",
            esc(&tid),
            TR_BTN
        ));
    } else if status == "completed" || status == "cancelled" {
        h.push_str(&format!(
            "<span style=\"font-size:13px;font-weight:700;color:{}\">{}</span>\
             <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button>",
            if status == "completed" {
                "#8ce08a"
            } else {
                "#bbb"
            },
            if status == "completed" {
                "取引完了"
            } else {
                "取引終了"
            },
            TR_PRIMARY
        ));
    }
    h.push_str("</div>");
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p style=\"font-size:13px;color:#ffd75e;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// 冒険手帳（WorldBoxCodexPanel.tsx）
// ---------------------------------------------------------------------------

use crate::wb_items::RECIPES;
use crate::wb_roles::{evaluate_achievements, ACHIEVEMENTS};

pub struct CodexState {
    pub tab: String,
    pub category: Option<String>,
    pub kind: Option<String>,
    pub sel_recipe: Option<String>,
    pub msg: Option<String>,
}

impl Default for CodexState {
    fn default() -> Self {
        CodexState {
            tab: "achievements".to_string(),
            category: None,
            kind: None,
            sel_recipe: None,
            msg: None,
        }
    }
}

pub fn recipe_kind_label(k: &str) -> &str {
    match k {
        "smelt" => "精錬",
        "cook" => "調理",
        "weave" => "織り",
        _ => "合成",
    }
}

const CD_BTN: &str = "min-height:32px;padding:3px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.08);color:#fff;font-size:12px;cursor:pointer";
const CD_TAB: &str = "min-height:34px;padding:3px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";
const CD_TAB_ON: &str = "min-height:34px;padding:3px 12px;border-radius:10px;border:1px solid rgba(255,210,62,0.85);background:rgba(255,210,62,0.22);color:#fff;font-size:13px;font-weight:700;cursor:pointer";

pub fn codex_html(st: &CodexState, profile: Option<&PlayerProfile>) -> String {
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"position:sticky;top:-12px;margin:-12px -14px 8px;padding:12px 14px 8px;background:rgba(10,12,20,0.98);border-bottom:1px solid rgba(255,255,255,0.12);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:15px\">冒険手帳</strong>\
         <button type=\"button\" data-wb-act=\"codex-tab\" data-wb-arg=\"achievements\" style=\"{}\">実績・称号</button>\
         <button type=\"button\" data-wb-act=\"codex-tab\" data-wb-arg=\"recipes\" style=\"{}\">レシピ図鑑</button>\
         <span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        if st.tab == "achievements" { CD_TAB_ON } else { CD_TAB },
        if st.tab == "recipes" { CD_TAB_ON } else { CD_TAB },
        CD_BTN
    ));
    let Some(profile) = profile else { return h };
    if st.tab == "achievements" {
        let results = evaluate_achievements(profile);
        let unlocked = results.iter().filter(|r| r.unlocked).count();
        h.push_str(&format!(
            "<p style=\"font-size:12px;opacity:0.8;margin:0\">達成 {} / {}</p>",
            unlocked,
            ACHIEVEMENTS.len()
        ));
        match &profile.title {
            Some(t) if !t.is_empty() => {
                h.push_str(&format!(
                    "<div style=\"display:flex;gap:8px;align-items:center;margin-top:6px\"><span style=\"color:#ffd75e;font-weight:700;font-size:13px\">装備中: {}</span><button type=\"button\" data-wb-act=\"codex-title\" data-wb-arg=\"\" style=\"{}\">外す</button></div>",
                    esc(t),
                    CD_BTN
                ));
            }
            _ => {
                h.push_str("<p style=\"font-size:13px;opacity:0.6;margin:6px 0 0\">称号: なし</p>");
            }
        }
        let cats: [(&str, Option<&str>); 5] = [
            ("すべて", None),
            ("開拓", Some("gather")),
            ("クラフト", Some("craft")),
            ("戦闘", Some("combat")),
            ("交流", Some("social")),
        ];
        h.push_str("<div style=\"display:flex;gap:6px;flex-wrap:wrap;margin-top:10px\">");
        for (label, cat) in cats {
            let on = st.category.as_deref() == cat;
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"codex-cat\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                cat.unwrap_or(""),
                if on { CD_TAB_ON } else { CD_BTN },
                label
            ));
        }
        h.push_str("</div>");
        for (def, res) in ACHIEVEMENTS.iter().zip(results.iter()) {
            if let Some(cat) = &st.category {
                if def.category != cat {
                    continue;
                }
            }
            let pct =
                ((res.current as f64 / def.target.max(1) as f64 * 100.0).round() as i64).min(100);
            let equipped = profile.title.as_deref() == Some(def.title);
            h.push_str(&format!(
                "<div style=\"padding:8px 0;border-bottom:1px solid rgba(255,255,255,0.08);display:flex;flex-direction:column;gap:5px\">\
                 <div style=\"display:flex;gap:8px;align-items:baseline\"><span style=\"font-size:13px;{}\">{}</span><span style=\"font-size:11px;opacity:0.72\">{}</span><span style=\"flex:1\"></span><span style=\"font-size:12px\">{}</span></div>\
                 <div style=\"display:flex;gap:8px;align-items:center\"><div style=\"flex:1;height:5px;border-radius:99px;background:rgba(255,255,255,0.12);overflow:hidden\"><div style=\"height:100%;width:{}%;background:{}\"></div></div>{}</div></div>",
                if res.unlocked { "color:#ffd75e" } else { "" },
                esc(def.name),
                esc(def.label),
                if res.unlocked {
                    "達成".to_string()
                } else {
                    format!("{} / {}", res.current, def.target)
                },
                pct,
                if res.unlocked { "#46a758" } else { "#ffd23e" },
                if res.unlocked {
                    format!(
                        "<button type=\"button\" data-wb-act=\"codex-title\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                        esc(def.title),
                        if equipped { CD_TAB_ON } else { CD_BTN },
                        if equipped {
                            format!("装備中: {}", def.title)
                        } else {
                            format!("称号: {}", def.title)
                        }
                    )
                } else {
                    format!("<span style=\"font-size:11px;opacity:0.55\">称号: {}</span>", esc(def.title))
                }
            ));
        }
    } else {
        let discovered: std::collections::HashSet<&str> = profile
            .discovered_recipes
            .iter()
            .map(|s| s.as_str())
            .collect();
        h.push_str(&format!(
            "<p style=\"font-size:12px;opacity:0.8;margin:0\">発見 {} / {}</p>",
            discovered.len(),
            RECIPES.len()
        ));
        let kinds: [(&str, Option<&str>); 5] = [
            ("すべて", None),
            ("合成", Some("craft")),
            ("精錬", Some("smelt")),
            ("調理", Some("cook")),
            ("織り", Some("weave")),
        ];
        h.push_str("<div style=\"display:flex;gap:6px;flex-wrap:wrap;margin-top:10px\">");
        for (label, k) in kinds {
            let on = st.kind.as_deref() == k;
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"codex-kind\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                k.unwrap_or(""),
                if on { CD_TAB_ON } else { CD_BTN },
                label
            ));
        }
        h.push_str("</div>");
        h.push_str(&format!(
            "<div style=\"margin-top:10px\">{}</div>",
            grid_open()
        ));
        for r in RECIPES.iter() {
            let kind = r.kind().as_str().to_string();
            if let Some(k) = &st.kind {
                if &kind != k {
                    continue;
                }
            }
            if discovered.contains(r.id) {
                h.push_str(&slot_html(
                    r.output,
                    if r.output_count > 1 {
                        Some(r.output_count)
                    } else {
                        None
                    },
                    None,
                    st.sel_recipe.as_deref() == Some(r.id),
                    false,
                    "codex-sel-recipe",
                    r.id,
                ));
            } else {
                h.push_str("<span style=\"display:inline-flex;width:48px;height:48px;border-radius:10px;border:1px dashed rgba(255,255,255,0.3);opacity:0.4;background:rgba(255,255,255,0.03);font-size:11px;font-weight:700;align-items:center;justify-content:center\" aria-label=\"未発見レシピ\">???</span>");
            }
        }
        h.push_str("</div>");
        if let Some(rid) = &st.sel_recipe {
            if let Some(r) = RECIPES.iter().find(|r| r.id == rid.as_str()) {
                if discovered.contains(r.id) {
                    h.push_str(&annotation_html(r.output));
                    let kind = r.kind().as_str().to_string();
                    let mut chips = String::new();
                    for (i, n) in r.inputs {
                        let icon = item_by_id(i)
                            .and_then(|d| d.icon())
                            .map(|u| format!("<img src=\"{}\" alt=\"\" width=\"16\" height=\"16\" style=\"image-rendering:pixelated\" />", esc(&u)))
                            .unwrap_or_default();
                        chips.push_str(&format!(
                            "<span style=\"display:inline-flex;gap:4px;align-items:center;background:rgba(255,255,255,0.07);border-radius:6px;padding:2px 6px;font-size:12px\">{} {}×{}</span>",
                            icon,
                            esc(item_by_id(i).map(|d| d.name).unwrap_or(i)),
                            n
                        ));
                    }
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin-top:8px\"><span style=\"font-size:12px;opacity:0.75\">{}</span>{}</div>",
                        recipe_kind_label(&kind),
                        chips
                    ));
                }
            }
        }
    }
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// ギルドショップ（WorldBoxGuildShopPanel.tsx）
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct GuildShopState {
    pub shop: Option<Value>,
    pub sel_listing: Option<String>,
    pub sel_sell_item: Option<String>,
    pub msg: Option<String>,
    pub busy: bool,
}

pub fn guild_shop_error_label(code: &str) -> String {
    match code {
        "too_far" => "区画の近くで買える",
        "insufficient_balance" => "コインが足りない",
        "not_enough_items" => "持ち物が足りない",
        "not_enough_stock" => "在庫が足りない",
        _ => "できない",
    }
    .to_string()
}

const GS_BTN: &str = "min-height:30px;padding:3px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";

pub fn guild_shop_html(st: &GuildShopState, profile: Option<&PlayerProfile>) -> String {
    let mut h = String::from(
        "<div style=\"position:sticky;top:-12px;margin:-12px -14px 0;padding:12px 14px 8px;background:rgba(16,20,18,0.98);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:15px\">ギルドショップ</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:30px;padding:3px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    let Some(shop) = &st.shop else {
        h.push_str("<p style=\"font-size:13px;opacity:0.75\">…</p>");
        return h;
    };
    let plot_fee = ji(shop, "plotFee");
    let my_guild = jstr(shop, "myGuildId");
    let my_role = jstr(shop, "myRole");
    let is_leader = my_role == "king" || my_role == "minister";
    let plots = jarr(shop, "plots");
    let my_plot_idx = plots
        .iter()
        .position(|p| !p.is_null() && jstr(p, "guildId") == my_guild && !my_guild.is_empty());
    for (idx, plot) in plots.iter().enumerate() {
        h.push_str("<div style=\"border-top:1px solid rgba(255,255,255,0.12);padding-top:8px;margin-top:8px\">");
        if plot.is_null() {
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center\"><strong>区画{}</strong><span style=\"opacity:0.7\">空き</span><span style=\"flex:1\"></span>{}</div>",
                idx + 1,
                if is_leader && my_plot_idx.is_none() {
                    format!(
                        "<button type=\"button\" data-wb-act=\"gs-register\" data-wb-arg=\"{}\" style=\"{}\">借りる（{}）</button>",
                        idx,
                        GS_BTN,
                        fmt_num(plot_fee)
                    )
                } else {
                    String::new()
                }
            ));
        } else {
            let guild_id = jstr(plot, "guildId");
            let is_mine_plot = !my_guild.is_empty() && guild_id == my_guild;
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center\"><strong>区画{}</strong><span>{}</span><span style=\"flex:1\"></span>{}</div>",
                idx + 1,
                esc(&jstr(plot, "guildName")),
                if is_mine_plot && is_leader {
                    format!(
                        "<button type=\"button\" data-wb-act=\"gs-unregister\" style=\"{}\">撤去</button>",
                        GS_BTN
                    )
                } else {
                    String::new()
                }
            ));
            let listings: Vec<&Value> = jarr(plot, "listings")
                .iter()
                .filter(|l| ji(l, "available") > 0)
                .collect();
            if listings.is_empty() {
                h.push_str("<p style=\"font-size:12px;opacity:0.65;margin:6px 0 0\">出品なし</p>");
            } else {
                h.push_str(grid_open());
                for l in &listings {
                    let lid = jstr(l, "id");
                    h.push_str(&slot_html(
                        &jstr(l, "itemId"),
                        Some(ji(l, "available")),
                        Some(&ji(l, "price").to_string()),
                        st.sel_listing.as_deref() == Some(lid.as_str()),
                        false,
                        "gs-sel-listing",
                        &lid,
                    ));
                }
                h.push_str("</div>");
                if let Some(lid) = &st.sel_listing {
                    if let Some(l) = listings.iter().find(|l| &jstr(l, "id") == lid) {
                        let item_id = jstr(l, "itemId");
                        h.push_str(&annotation_html(&item_id));
                        let can_unlist = jbool(l, "mine") || (is_mine_plot && is_leader);
                        h.push_str(&format!(
                            "<div style=\"display:flex;gap:8px;margin-top:8px\">\
                             <button type=\"button\" data-wb-act=\"gs-buy\" data-wb-arg=\"{}\" style=\"{}\">買う（{}）</button>{}</div>",
                            esc(lid),
                            GS_BTN,
                            fmt_num(ji(l, "price")),
                            if can_unlist {
                                format!(
                                    "<button type=\"button\" data-wb-act=\"gs-unlist\" data-wb-arg=\"{}\" style=\"{}\">下げる</button>",
                                    esc(lid),
                                    GS_BTN
                                )
                            } else {
                                String::new()
                            }
                        ));
                    }
                }
            }
        }
        h.push_str("</div>");
    }
    if my_plot_idx.is_some() {
        h.push_str("<div style=\"border-top:1px solid rgba(255,255,255,0.12);padding-top:10px;margin-top:10px\"><p style=\"font-size:13px;font-weight:700;margin:0 0 8px\">出品する</p>");
        if let Some(p) = profile {
            h.push_str(grid_open());
            for (id, c) in owned_items(&p.items) {
                h.push_str(&slot_html(
                    id,
                    Some(c),
                    None,
                    st.sel_sell_item.as_deref() == Some(id),
                    false,
                    "gs-sel-sell",
                    id,
                ));
            }
            h.push_str("</div>");
        }
        h.push_str(&format!(
            "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px;flex-wrap:wrap\">\
             <input data-wb-gs-count type=\"number\" min=\"1\" max=\"999\" value=\"1\" style=\"width:64px;min-height:30px;padding:3px 8px;border-radius:8px\" />\
             <input data-wb-gs-price type=\"number\" min=\"1\" value=\"100\" style=\"width:84px;min-height:30px;padding:3px 8px;border-radius:8px\" />\
             <button type=\"button\" data-wb-act=\"gs-list\" style=\"{}\"{}>出品</button></div></div>",
            GS_BTN,
            if st.sel_sell_item.is_none() { " disabled" } else { "" }
        ));
    }
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:10px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// 自動収穫機（WorldBoxMachinePanel.tsx）
// ---------------------------------------------------------------------------

pub struct MachineState {
    pub x: i64,
    pub y: i64,
    pub machine: Option<Value>,
    pub sel_buffer: Option<String>,
    pub msg: Option<String>,
    pub busy: bool,
}

pub fn machine_error_label(code: &str) -> String {
    match code {
        "empty" => "まだ何もない",
        "bad_code" => "コードが違う",
        "not_enough_items" => "種が足りない",
        _ => "できない",
    }
    .to_string()
}

pub const DEVICE_INTERVAL_CHOICES: [i64; 3] = [30, 60, 300];
pub const DEVICE_TRIGGERS: [(&str, &str); 3] = [
    ("mature", "成熟したら"),
    ("intruder", "侵入検知"),
    ("buffer_full", "バッファ満杯"),
];
pub const DEVICE_ACTIONS: [(&str, &str); 3] = [
    ("harvest", "収穫"),
    ("harvest_replant", "収穫+種まき"),
    ("discord_alert", "Discord通知"),
];

pub struct DevicePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub program: (&'static str, &'static str, i64, bool, bool),
}

/// machines.ts の DEVICE_PRESETS（program = trigger/action/interval/enabled/autoStore）。
pub const DEVICE_PRESETS: [DevicePreset; 7] = [
    DevicePreset {
        id: "standard",
        name: "標準収穫",
        program: ("mature", "harvest", 60, true, false),
    },
    DevicePreset {
        id: "swift",
        name: "こまめ収穫",
        program: ("mature", "harvest", 30, true, false),
    },
    DevicePreset {
        id: "eco",
        name: "のんびり収穫",
        program: ("mature", "harvest", 300, true, false),
    },
    DevicePreset {
        id: "replant",
        name: "自動種まき",
        program: ("mature", "harvest_replant", 60, true, false),
    },
    DevicePreset {
        id: "chest",
        name: "箱へ自動収納",
        program: ("mature", "harvest_replant", 60, true, true),
    },
    DevicePreset {
        id: "sentinel",
        name: "侵入警戒通知",
        program: ("intruder", "discord_alert", 60, true, false),
    },
    DevicePreset {
        id: "buffer_alert",
        name: "満杯通知",
        program: ("buffer_full", "discord_alert", 300, true, false),
    },
];

const MC_BTN: &str = "min-height:32px;padding:4px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";
const MC_INPUT: &str = "min-height:32px;padding:4px 8px;border-radius:8px";

pub fn machine_html(st: &MachineState, profile: Option<&PlayerProfile>) -> String {
    let mut h = String::from(
        "<div style=\"position:sticky;top:-10px;margin:-10px -12px 0;padding:10px 12px 6px;background:rgba(16,20,18,0.98);display:flex;gap:8px;align-items:center;z-index:2\">\
         <strong style=\"font-size:14px\">自動収穫機</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:4px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    let Some(m) = &st.machine else {
        h.push_str("<p style=\"font-size:13px;opacity:0.75\">…</p>");
        return h;
    };
    let buffered = ji(m, "buffered");
    let buffer = m.get("buffer").cloned().unwrap_or(Value::Null);
    let program = m.get("program").cloned().unwrap_or(Value::Null);
    if buffered <= 0 {
        h.push_str("<p style=\"font-size:13px;opacity:0.75;margin:10px 0 0\">バッファは空</p>");
    } else {
        h.push_str(grid_open());
        if let Some(obj) = buffer.as_object() {
            for (id, c) in obj {
                let cnt = c.as_i64().unwrap_or(0);
                if cnt <= 0 {
                    continue;
                }
                h.push_str(&slot_html(
                    id,
                    Some(cnt),
                    None,
                    st.sel_buffer.as_deref() == Some(id.as_str()),
                    false,
                    "mc-sel-buffer",
                    id,
                ));
            }
        }
        h.push_str("</div>");
        if let Some(id) = &st.sel_buffer {
            h.push_str(&annotation_html(id));
        }
        h.push_str(&format!(
            "<div style=\"margin-top:8px\"><button type=\"button\" data-wb-act=\"mc-collect\" style=\"{}\">回収</button></div>",
            MC_BTN
        ));
    }
    // 種補充。
    if let Some(p) = profile {
        let seeds: Vec<(&str, i64)> = crate::wb_items::CROPS
            .iter()
            .filter_map(|c| {
                let have = p.items.get(c.seed_id).copied().unwrap_or(0);
                if have > 0 {
                    Some((c.seed_id, have))
                } else {
                    None
                }
            })
            .collect();
        if !seeds.is_empty() {
            h.push_str("<p style=\"font-size:12px;margin:12px 0 6px\">種補充</p><div style=\"display:flex;gap:6px;flex-wrap:wrap\">");
            for (seed_id, have) in seeds {
                let name = item_by_id(seed_id).map(|d| d.name).unwrap_or(seed_id);
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"mc-deposit\" data-wb-arg=\"{}\" style=\"{}\">{} +{}</button>",
                    seed_id,
                    MC_BTN,
                    esc(name),
                    have.min(10)
                ));
            }
            h.push_str("</div>");
        }
    }
    let enabled = jbool(&program, "enabled");
    let auto_store = jbool(&program, "autoStore");
    let trigger = jstr(&program, "trigger");
    let action = jstr(&program, "action");
    let interval = ji(&program, "intervalSec");
    let mut trigger_opts = String::new();
    for (v, label) in DEVICE_TRIGGERS {
        trigger_opts.push_str(&format!(
            "<option value=\"{}\"{}>{}</option>",
            v,
            if trigger == v { " selected" } else { "" },
            label
        ));
    }
    let mut action_opts = String::new();
    for (v, label) in DEVICE_ACTIONS {
        action_opts.push_str(&format!(
            "<option value=\"{}\"{}>{}</option>",
            v,
            if action == v { " selected" } else { "" },
            label
        ));
    }
    let mut interval_opts = String::new();
    for sec in DEVICE_INTERVAL_CHOICES {
        interval_opts.push_str(&format!(
            "<option value=\"{}\"{}>{}秒ごと</option>",
            sec,
            if interval == sec { " selected" } else { "" },
            sec
        ));
    }
    let mut preset_opts = String::from("<option value=\"\">プリセット…</option>");
    for p in DEVICE_PRESETS {
        preset_opts.push_str(&format!("<option value=\"{}\">{}</option>", p.id, p.name));
    }
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;flex-wrap:wrap;margin-top:12px;align-items:center\">\
         <button type=\"button\" data-wb-act=\"mc-toggle-enabled\" aria-pressed=\"{}\" style=\"{};{}\">{}</button>\
         <select data-wb-mc-interval style=\"{}\">{}</select>\
         <select data-wb-mc-preset style=\"{}\">{}</select>\
         <select data-wb-mc-trigger style=\"{}\">{}</select>\
         <select data-wb-mc-action style=\"{}\">{}</select>\
         <button type=\"button\" data-wb-act=\"mc-toggle-store\" aria-pressed=\"{}\" style=\"{};{}\">収納へ搬出 {}</button></div>",
        enabled,
        MC_BTN,
        if enabled { "" } else { "opacity:0.55" },
        if enabled { "稼働中" } else { "停止中" },
        MC_INPUT,
        interval_opts,
        MC_INPUT,
        preset_opts,
        MC_INPUT,
        trigger_opts,
        MC_INPUT,
        action_opts,
        auto_store,
        MC_BTN,
        if auto_store { "" } else { "opacity:0.55" },
        if auto_store { "ON" } else { "OFF" }
    ));
    h.push_str(&format!(
        "<p style=\"font-size:12px;opacity:0.85;margin:10px 0 0;word-break:break-all\">共有コード: {}</p>\
         <div style=\"display:flex;gap:8px;margin-top:8px\"><input data-wb-mc-code type=\"text\" placeholder=\"WB1.…\" style=\"flex:1;{}\" />\
         <button type=\"button\" data-wb-act=\"mc-apply-code\" style=\"{}\">取り込む</button></div>",
        esc(&jstr(m, "code")),
        MC_INPUT,
        MC_BTN
    ));
    if let Some(msg) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:8px 0 0\">{}</p>",
            esc(msg)
        ));
    }
    h
}

// ---------------------------------------------------------------------------
// スタンプ帳（WorldBoxStampPanel.tsx）＋ 博物館（WorldBoxArchivePanel.tsx）
// ---------------------------------------------------------------------------

use crate::wb_discovery::{discovery_rank, DiscoveryState, LOBBY_DISTRICTS, LOBBY_SECRET_ROOMS};

pub struct StampState {
    pub tab: String,
}

impl Default for StampState {
    fn default() -> Self {
        StampState {
            tab: "map".to_string(),
        }
    }
}

const ST_BTN: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:12px;cursor:pointer";
const ST_TAB_ON: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid #ffd86b;background:rgba(255,200,80,0.28);color:#fff;font-size:12px;font-weight:700;cursor:pointer";

/// (x, y, w, h, r, fill, stroke, opacity)
type StampRect = (f64, f64, f64, f64, f64, &'static str, &'static str, f64);

const STAMP_RECTS: [StampRect; 13] = [
    (2.0, 4.0, 57.0, 44.0, 3.0, "#252c44", "#475580", 0.6),
    (60.0, 4.0, 66.0, 44.0, 3.0, "#2a3529", "#536e4f", 0.6),
    (127.0, 6.0, 27.0, 41.0, 2.0, "#2d293e", "#625a82", 0.6),
    (2.0, 48.0, 17.0, 15.0, 2.0, "#3a2f4d", "#8b71b8", 0.8),
    (22.0, 48.0, 37.0, 42.0, 3.0, "#223632", "#48756a", 0.6),
    (2.0, 70.0, 21.0, 20.0, 2.0, "#203144", "#4c749e", 0.6),
    (59.0, 49.0, 95.0, 41.0, 3.0, "#2b2b42", "#5c5e8a", 0.6),
    (156.0, 4.0, 65.0, 43.0, 3.0, "#3e2636", "#8a4f74", 0.7),
    (156.0, 48.0, 35.0, 43.0, 3.0, "#383024", "#8c7550", 0.7),
    (192.0, 48.0, 29.0, 53.0, 3.0, "#1e3848", "#4c8ca8", 0.7),
    (4.0, 93.0, 96.0, 40.0, 3.0, "#262838", "#565b7d", 0.7),
    (101.0, 93.0, 90.0, 40.0, 3.0, "#24223c", "#625ca0", 0.7),
    (0.0, 0.0, 0.0, 0.0, 0.0, "", "", 0.0),
];

pub fn stamp_html(
    st: &StampState,
    disc: &DiscoveryState,
    player_x: f64,
    player_y: f64,
    current_area: &str,
) -> String {
    let rank = discovery_rank(disc);
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;flex-wrap:wrap\">\
         <strong style=\"font-size:15px\">🧭 デパート総合案内・館内マップ＆スタンプ帳</strong>\
         <span style=\"font-size:11px;padding:2px 8px;border-radius:99px;background:rgba(255,215,100,0.16);border:1px solid rgba(255,215,100,0.38);color:#ffe084;font-weight:700\">{} {} ({}%)</span>\
         <span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        rank.badge, rank.title, rank.progress_pct, ST_BTN
    ));
    h.push_str(&format!(
        "<p style=\"font-size:12px;color:#cbd4e8;margin:10px 0 0\">📍 現在地：{} (X {} / Y {})</p>\
         <p style=\"font-size:12px;color:#cbd4e8;margin:2px 0 0\">🗺 地区 {}/20</p>\
         <p style=\"font-size:12px;color:#cbd4e8;margin:2px 0 0\">🗝 秘密部屋 {}/6</p>",
        esc(current_area),
        player_x.floor() as i64,
        player_y.floor() as i64,
        disc.districts.len(),
        disc.secret_rooms.len()
    ));
    h.push_str("<div style=\"display:flex;gap:8px;margin-top:10px;flex-wrap:wrap\">");
    for (id, label) in [
        ("map", "🗺 館内フロアマップ".to_string()),
        (
            "stamps",
            format!("🏅 探索スタンプ ({}/20)", disc.districts.len()),
        ),
        (
            "secrets",
            format!("🗝 秘密部屋の手がかり ({}/6)", disc.secret_rooms.len()),
        ),
    ] {
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"stamp-tab\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
            id,
            if st.tab == id { ST_TAB_ON } else { ST_BTN },
            label
        ));
    }
    h.push_str("</div>");

    match st.tab.as_str() {
        "stamps" => {
            h.push_str("<div style=\"display:grid;grid-template-columns:repeat(auto-fill,minmax(185px,1fr));gap:6px;margin-top:10px\">");
            for d in LOBBY_DISTRICTS {
                let found = disc.districts.iter().any(|x| x == d.id);
                h.push_str(&format!(
                    "<div style=\"padding:7px 9px;border-radius:9px;font-size:12px;background:{};border:1px solid {}\">\
                     <div style=\"font-weight:700;color:{}\">{} {}</div><div style=\"font-size:10px;color:#aab4ca\">{}</div></div>",
                    if found { "rgba(110,220,150,0.14)" } else { "rgba(255,255,255,0.04)" },
                    if found { "rgba(110,220,150,0.45)" } else { "rgba(255,255,255,0.12)" },
                    if found { "#9cf5be" } else { "#9aa4bc" },
                    if found { "✅" } else { "⬜" },
                    esc(d.name),
                    esc(d.area_hint)
                ));
            }
            h.push_str("</div>");
        }
        "secrets" => {
            for (i, room) in LOBBY_SECRET_ROOMS.iter().enumerate() {
                let found = disc.secret_rooms.iter().any(|x| x == room.id);
                h.push_str(&format!(
                    "<div style=\"padding:9px 11px;border-radius:10px;margin-top:8px;background:{};border:{}\">\
                     <div style=\"font-size:13px;{}\">{}</div>\
                     <p style=\"font-size:12px;color:#dce2f2;margin:4px 0 0\">{}</p></div>",
                    if found { "rgba(255,210,80,0.12)" } else { "rgba(255,255,255,0.05)" },
                    if found {
                        "1px solid rgba(255,210,80,0.45)"
                    } else {
                        "1px dashed rgba(255,255,255,0.2)"
                    },
                    if found { "color:#ffe07d" } else { "color:#c7cde0" },
                    if found {
                        format!("🗝️ {}", room.name)
                    } else {
                        format!("❓ 秘密部屋 #{}（未発見）", i + 1)
                    },
                    if found {
                        format!("{}<br /><span style=\"font-size:11px;color:#a5f0be\">発見済み</span>", esc(room.hint))
                    } else {
                        esc(room.riddle)
                    }
                ));
            }
        }
        _ => {
            // マップ SVG。
            let mut svg = String::from("<svg viewBox=\"0 0 224 136\" style=\"width:100%;border-radius:10px;background:#0b0d14;border:1px solid rgba(255,255,255,0.18);margin-top:10px\">");
            for (x, y, w, ht, rx, fill, stroke, sw) in STAMP_RECTS.iter().take(12) {
                svg.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
                    x, y, w, ht, rx, fill, stroke, sw
                ));
            }
            svg.push_str("<ellipse cx=\"93\" cy=\"26\" rx=\"28\" ry=\"17\" fill=\"none\" stroke=\"#c8b470\" stroke-width=\"1.5\" opacity=\"0.6\" />");
            for d in LOBBY_DISTRICTS {
                let found = disc.districts.iter().any(|x| x == d.id);
                let name6: String = d.name.chars().take(6).collect();
                svg.push_str(&format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"2.2\" fill=\"{}\" stroke=\"#0d111a\" stroke-width=\"0.6\" />\
                     <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"3.4\" fill=\"{}\">{}</text>",
                    d.cx,
                    d.cy,
                    if found { "#78e8a8" } else { "#66708a" },
                    d.cx,
                    d.cy as f64 - 3.2,
                    if found { "#e8fff0" } else { "#9aa5be" },
                    esc(&name6)
                ));
            }
            for room in LOBBY_SECRET_ROOMS {
                if !disc.secret_rooms.iter().any(|x| x == room.id) {
                    continue;
                }
                let (x0, y0, x1, y1) = room.bounds;
                let name5: String = room.name.chars().take(5).collect();
                svg.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"1.5\" fill=\"rgba(255,210,70,0.22)\" stroke=\"#ffd84d\" stroke-width=\"0.9\" />\
                     <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"3.2\" fill=\"#ffe89e\">★{}</text>",
                    x0,
                    y0,
                    x1 - x0 + 1,
                    y1 - y0 + 1,
                    room.cx,
                    room.cy as f64 + 1.5,
                    esc(&name5)
                ));
            }
            svg.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"3.4\" fill=\"rgba(255,95,95,0.35)\" /><circle cx=\"{}\" cy=\"{}\" r=\"1.9\" fill=\"#ff5e6c\" stroke=\"#fff\" stroke-width=\"0.7\" /></svg>",
                player_x, player_y, player_x, player_y
            ));
            h.push_str(&svg);
            h.push_str(&format!(
                "<div style=\"display:flex;gap:12px;font-size:11px;color:#b8c2d8;margin-top:8px;flex-wrap:wrap\"><span>🔴 現在地</span><span>🟢 踏破済み地区</span><span>★ 発見済み秘密部屋（未発見は非表示）</span><span style=\"flex:1\"></span><span>🎯射的最高 {}点 / 🔐暗号解錠 {}回</span></div>",
                disc.best_shooting_score, disc.vault_clears
            ));
        }
    }
    h
}

// --- 博物館 ---

pub struct ArchiveState {
    pub tab: String,
    pub quiz_idx: usize,
    pub feedback: Option<String>,
}

impl Default for ArchiveState {
    fn default() -> Self {
        ArchiveState {
            tab: "exhibits".to_string(),
            quiz_idx: 0,
            feedback: None,
        }
    }
}

pub struct Exhibit {
    pub id: &'static str,
    pub title: &'static str,
    pub era: &'static str,
    pub body: &'static str,
    pub note: &'static str,
}

pub const EXHIBITS: [Exhibit; 4] = [
    Exhibit {
        id: "grand_hall",
        title: "第一展示：中央噴水広場とデパート大拡張計画",
        era: "建築記・第一期〜第三期",
        body: "かつて中央広場とコロッセオ、鍛冶街だけだった小さな館は、東西南へ大きく枝分かれした迷宮型デパート＆テーマパークへと成長した。全20の個性豊かな地区がアーチ橋と吹抜アトリウムで立体的に結ばれている。",
        note: "建築メモ：壁一枚の向こう側に、図面に記されない保守通路が残されているという。",
    },
    Exhibit {
        id: "secret_architecture",
        title: "第二展示：隠し通路の紋章と「透ける壁」の法則",
        era: "建築記・極秘設計図",
        body: "館内には6つの隠し部屋が存在する。偽装されたレンガ壁、抜けられる生垣、裏口のあるタペストリーや本棚は、近づくことでその輪郭が半透明に揺らぎ、内側へ歩み入ることができる。",
        note: "特別報告：最深部の『VIP秘密クラブ』だけは物理的に地上から孤立しており、地下モールの南東幕裏から階段ワープでのみ到達できる。",
    },
    Exhibit {
        id: "aquarium_wonder",
        title: "第三展示：ワンダーランド遊園地＆クリスタル迷宮館",
        era: "東翼・新設テーマパーク棟",
        body: "東の競馬場を抜けた先に広がるのは、縁日射的場と生垣迷路が連なるワンダーランド遊園地、3階層吹抜の総合デパートアトリウム、そして青い水槽と結晶が輝くクリスタル迷宮館だ。",
        note: "噂話：迷路北東の行き止まりの生垣の奥では、時おり鈴の音が聴こえるという。",
    },
    Exhibit {
        id: "basement_network",
        title: "第四展示：地下大迷宮モールと怪盗のバックヤード",
        era: "南翼・地下街記録",
        body: "南の桟橋・屋外劇場から地下連絡橋を降りると、雑貨店と飲食店が軒を連ねる地下大迷宮モールが広がる。その南壁の裏側には、怪盗団と支配人が暗号金庫を置いたバックヤード迷路が走っている。",
        note: "調査メモ：地下モールの南壁には3箇所もの偽装入口が確認されている。",
    },
];

pub struct QuizItem {
    pub id: &'static str,
    pub question: &'static str,
    pub choices: [&'static str; 4],
    pub answer_idx: usize,
    pub explain: &'static str,
}

pub const QUIZ_ITEMS: [QuizItem; 5] = [
    QuizItem {
        id: "q_rooms",
        question: "広大なロビーの中に隠されている『秘密部屋』は全部でいくつある？",
        choices: ["3つ", "4つ", "6つ", "8つ"],
        answer_idx: 2,
        explain: "東回廊の秘宝金庫室・星読みプラネタリウム・妖精の祠・王家の秘密書庫・怪盗の隠し金庫室・地下VIP秘密クラブの計6つ！",
    },
    QuizItem {
        id: "q_vip",
        question: "地上から完全に切り離された『地下VIP秘密クラブ』へ行く唯一の方法は？",
        choices: [
            "競馬場の柵を飛び越える",
            "スターライト展望モール南東のタペストリー裏の階段ワープ",
            "噴水に100回小銭を投げる",
            "コロッセオの中央から潜る",
        ],
        answer_idx: 1,
        explain: "スターライト展望モール南東隅（187,127）のタペストリー裏の隠し階段から空間ワープで移動できます。",
    },
    QuizItem {
        id: "q_districts",
        question: "デパート＆テーマパークロビーには現在いくつの探索地区（スタンプ対象）がある？",
        choices: ["10地区", "15地区", "20地区", "25地区"],
        answer_idx: 2,
        explain: "",
    },
    QuizItem {
        id: "q_shooting",
        question: "縁日カーニバル射的場で、撃つと大きく減点されてコンボが途切れる的は？",
        choices: ["👑 王冠", "🏮 提灯", "💣 爆弾", "🦆 アヒル"],
        answer_idx: 2,
        explain: "💣 爆弾の的を撃つと -120点＆コンボリセット！ 👑 王冠は180点の高得点です。",
    },
    QuizItem {
        id: "q_passage",
        question: "隠し扉（壁・生垣・本棚・タペストリー）を見分ける一番のヒントは？",
        choices: [
            "近くに歩み寄ると半透明に透けて奥へすり抜けられる",
            "叩くと爆発する",
            "ジャンプキーで乗り越える",
            "店員に1000G払う",
        ],
        answer_idx: 0,
        explain: "怪しい場所の壁や装飾に近づくと半透明に変化し、そのまま通り抜けられます！",
    },
];

pub fn quiz_explain(item: &QuizItem) -> String {
    if item.id == "q_districts" {
        format!(
            "現在は合計 {} 地区と {} つの秘密部屋が存在します。",
            LOBBY_DISTRICTS.len(),
            LOBBY_SECRET_ROOMS.len()
        )
    } else {
        item.explain.to_string()
    }
}

const AR_BTN: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:12px;cursor:pointer";
const AR_TAB_ON: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid #6fe8d4;background:rgba(85,205,185,0.3);color:#fff;font-size:12px;font-weight:700;cursor:pointer";

pub fn archive_html(st: &ArchiveState, disc: &DiscoveryState) -> String {
    let cleared = disc.quiz_cleared_ids.len();
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;flex-wrap:wrap\">\
         <strong style=\"font-size:15px\">🏛️ WORLDBOX 博物館・歴史資料館</strong>\
         <span style=\"font-size:12px;color:#8ee8d8\">クイズ {}/5</span><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>\
         <div style=\"display:flex;gap:8px;margin-top:10px\">\
         <button type=\"button\" data-wb-act=\"archive-tab\" data-wb-arg=\"exhibits\" style=\"{}\">📜 展示資料を読む</button>\
         <button type=\"button\" data-wb-act=\"archive-tab\" data-wb-arg=\"quiz\" style=\"{}\">🎓 学芸員クイズ</button></div>",
        cleared,
        AR_BTN,
        if st.tab == "exhibits" { AR_TAB_ON } else { AR_BTN },
        if st.tab == "quiz" { AR_TAB_ON } else { AR_BTN }
    ));
    if st.tab == "exhibits" {
        for e in EXHIBITS {
            h.push_str(&format!(
                "<div style=\"padding:10px;border-radius:10px;background:rgba(255,255,255,0.06);border:1px solid rgba(255,255,255,0.12);margin-top:10px\">\
                 <div style=\"display:flex;gap:8px;justify-content:space-between\"><span style=\"font-size:13px;color:#9bf2e3\">{}</span><span style=\"font-size:11px;color:#b6c2cf\">{}</span></div>\
                 <p style=\"font-size:12px;line-height:1.55;color:#e5eaf2;margin:6px 0 0\">{}</p>\
                 <p style=\"font-size:11px;color:#ffd88a;margin:6px 0 0\">{}</p></div>",
                esc(e.title),
                esc(e.era),
                esc(e.body),
                esc(e.note)
            ));
        }
    } else {
        h.push_str("<div style=\"display:flex;gap:6px;flex-wrap:wrap;margin-top:10px\">");
        for (i, q) in QUIZ_ITEMS.iter().enumerate() {
            let done = disc.quiz_cleared_ids.iter().any(|x| x == q.id);
            let style = if i == st.quiz_idx {
                "min-height:30px;padding:2px 10px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(85,205,185,0.35);color:#fff;cursor:pointer"
            } else if done {
                "min-height:30px;padding:2px 10px;border-radius:9px;border:1px solid #7be495;background:rgba(120,220,140,0.2);color:#fff;cursor:pointer"
            } else {
                AR_BTN
            };
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"archive-quiz-sel\" data-wb-arg=\"{}\" style=\"{}\">Q{} {}</button>",
                i,
                style,
                i + 1,
                if done { "✓" } else { "" }
            ));
        }
        h.push_str("</div>");
        let q = &QUIZ_ITEMS[st.quiz_idx.min(QUIZ_ITEMS.len() - 1)];
        h.push_str(&format!(
            "<div style=\"padding:12px;border-radius:10px;background:rgba(255,255,255,0.06);border:1px solid rgba(255,255,255,0.16);margin-top:10px\">\
             <p style=\"font-size:14px;font-weight:700;margin:0\">Q{}. {}</p>",
            st.quiz_idx + 1,
            esc(q.question)
        ));
        for (i, c) in q.choices.iter().enumerate() {
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"archive-quiz-answer\" data-wb-arg=\"{}\" style=\"display:block;width:100%;text-align:left;padding:7px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.08);color:#fff;cursor:pointer;margin-top:6px\">{}. {}</button>",
                i,
                i + 1,
                esc(c)
            ));
        }
        h.push_str("</div>");
        if let Some(fb) = &st.feedback {
            let ok = fb.starts_with('⭕');
            h.push_str(&format!(
                "<p style=\"margin-top:10px;padding:8px 10px;border-radius:8px;background:rgba(0,0,0,0.35);font-size:12px;color:{}\">{}</p>",
                if ok { "#8ff0b4" } else { "#ff9fa8" },
                esc(fb)
            ));
        }
    }
    h
}

// ---------------------------------------------------------------------------
// おみくじ（WorldBoxShrinePanel.tsx）
// ---------------------------------------------------------------------------

use crate::wb_discovery::FortuneRecord;

pub struct FortuneTier {
    pub rank: &'static str,
    pub color: &'static str,
    pub weight: i64,
    pub messages: [&'static str; 2],
}

pub const FORTUNE_TIERS: [FortuneTier; 7] = [
    FortuneTier {
        rank: "超大吉",
        color: "#ffd84d",
        weight: 6,
        messages: [
            "隠されし扉が次々と開く奇跡の日。デパートの迷宮があなたを歓迎している。",
            "星々と精霊の祝福が揃い、秘宝の金庫さえも自ら口を開く兆し。",
        ],
    },
    FortuneTier {
        rank: "大吉",
        color: "#ff8c5a",
        weight: 18,
        messages: [
            "思いがけない裏通路から素晴らしい発見あり。隅のタペストリーに注意。",
            "縁日の射的もカジノの風も追い風。迷ったら東の棟へ足を伸ばそう。",
        ],
    },
    FortuneTier {
        rank: "中吉",
        color: "#7be495",
        weight: 26,
        messages: [
            "地図に描かれていない壁の向こうに近道が眠る。焦らず散策すると吉。",
            "古い本棚や生垣の切れ目を見つめれば、新たな景色が広がる。",
        ],
    },
    FortuneTier {
        rank: "小吉",
        color: "#78c8ff",
        weight: 22,
        messages: [
            "スタンプを集めて歩くほど運気が上向く。まずは館内の案内デスクを巡ろう。",
            "音楽に耳を澄ませれば心も軽やか。地下モールの音響が福を呼ぶ。",
        ],
    },
    FortuneTier {
        rank: "吉",
        color: "#d6d9e6",
        weight: 16,
        messages: [
            "平穏で心地よい冒険日和。噴水に小銭を投げて一息つくのがおすすめ。",
            "仲間と語らいながら歩けば、見落としていた名所が見つかるはず。",
        ],
    },
    FortuneTier {
        rank: "末吉",
        color: "#b7b4c9",
        weight: 8,
        messages: [
            "今は準備と観察のとき。博物館で知識を蓄えてから謎解きに挑むと良い。",
            "急がば回れ。迷路の突き当たりこそ、よく確かめてみよう。",
        ],
    },
    FortuneTier {
        rank: "凶",
        color: "#f26b7a",
        weight: 4,
        messages: [
            "射的の爆弾的と壁の角に注意。おみくじを結んで厄を払えば一転して吉！",
            "迷いやすい相。総合案内のフロアマップで現在地を確かめよう。",
        ],
    },
];

pub const LUCKY_ITEMS: [&str; 7] = [
    "古い真鍮の鍵",
    "星屑のランタン",
    "紅白の縁日お面",
    "アクアマリン片",
    "地下モールの切符",
    "アンティーク羅針盤",
    "金のコルク栓",
];

pub const LUCKY_DIRS: [&str; 5] = [
    "北東の迷路",
    "東回廊の中庭",
    "南東の展望幕",
    "地下の裏通り",
    "大水槽の北",
];

/// 重み付き抽選（r は 0..1 の乱数）。
pub fn draw_fortune_tier(r: f64) -> &'static FortuneTier {
    let total: i64 = FORTUNE_TIERS.iter().map(|t| t.weight).sum();
    let mut rest = r * total as f64;
    for t in FORTUNE_TIERS.iter() {
        rest -= t.weight as f64;
        if rest <= 0.0 {
            return t;
        }
    }
    &FORTUNE_TIERS[0]
}

pub fn fortune_tier_color(rank: &str) -> &'static str {
    FORTUNE_TIERS
        .iter()
        .find(|t| t.rank == rank)
        .map(|t| t.color)
        .unwrap_or("#ffd84d")
}

pub struct ShrineState {
    pub fortune: Option<FortuneRecord>,
    pub shaking_until: f64,
}

impl Default for ShrineState {
    fn default() -> Self {
        ShrineState {
            fortune: None,
            shaking_until: 0.0,
        }
    }
}

const SH_BTN: &str = "min-height:36px;padding:6px 14px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:13px;cursor:pointer";

pub fn shrine_html(st: &ShrineState, fortune_count: usize, now_ms: f64) -> String {
    let shaking = now_ms < st.shaking_until;
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;flex-wrap:wrap\">\
         <strong style=\"font-size:15px\">⛩️ おみくじ神社・占いの祠</strong>\
         <span style=\"font-size:12px;color:#c9c4b0\">累計 {} 回</span><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>\
         <p style=\"font-size:12px;color:#cfcfe0;line-height:1.55;margin:10px 0 0\">祠の御神籤を引くと今日の運勢とともに、まだ見ぬ<strong>秘密の部屋</strong>に関する神託が授けられます。</p>",
        fortune_count, SH_BTN
    ));
    if let Some(f) = &st.fortune {
        let color = fortune_tier_color(&f.rank);
        h.push_str(&format!(
            "<div style=\"padding:12px;border-radius:10px;background:rgba(255,255,255,0.06);border:1px solid {}55;margin-top:12px\">\
             <div style=\"display:flex;gap:8px;align-items:center\"><span style=\"color:{};font-size:20px;font-weight:800;letter-spacing:0.08em\">{}</span>{}</div>\
             <p style=\"font-size:13px;line-height:1.6;margin:8px 0 0\">{}</p>\
             <div style=\"display:grid;grid-template-columns:1fr 1fr;gap:6px;font-size:12px;color:#d4d8e8;margin-top:10px\">\
             <span>🔮 幸運の品：{}</span><span>🧭 吉方位：{}</span></div>\
             <div style=\"padding:8px 10px;border-radius:8px;background:rgba(255,215,120,0.08);border:1px dashed rgba(255,215,120,0.3);font-size:12px;color:#ffe49e;margin-top:10px\"><strong>神託の囁き：</strong>{}</div></div>",
            color,
            color,
            esc(&f.rank),
            if f.tied {
                "<span style=\"font-size:11px;padding:2px 8px;border-radius:99px;background:rgba(120,220,160,0.18);color:#8ef0b2\">奉納結び済み</span>"
            } else {
                ""
            },
            esc(&f.message),
            esc(&f.lucky_item),
            esc(&f.lucky_dir),
            esc(&f.secret_whisper)
        ));
    }
    h.push_str("<div style=\"display:flex;gap:8px;margin-top:12px\">");
    h.push_str(&format!(
        "<button type=\"button\" data-wb-act=\"shrine-draw\" style=\"flex:1;min-height:36px;padding:6px 14px;border-radius:9px;font-size:13px;font-weight:700;cursor:pointer;{}\"{}>{}</button>",
        if shaking {
            "border:1px solid rgba(255,255,255,0.35);background:rgba(255,210,90,0.22);color:#fff"
        } else {
            "border:1px solid rgba(255,200,150,0.45);background:linear-gradient(135deg, rgba(220,90,70,0.85), rgba(185,55,55,0.9));color:#fff"
        },
        if shaking { " disabled" } else { "" },
        if shaking { "御神籤を振っています…" } else { "🎍 おみくじを引く" }
    ));
    if let Some(f) = &st.fortune {
        if !f.tied {
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"shrine-tie\" style=\"{}\">🎀 おみくじを結ぶ</button>",
                SH_BTN
            ));
        }
    }
    h.push_str("</div>");
    h
}

// ---------------------------------------------------------------------------
// 暗号金庫（WorldBoxVaultPuzzlePanel.tsx）
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub struct CircuitCell {
    pub is_l: bool,
    pub rot: i64,
}

pub struct VaultState {
    pub tab: String,
    pub msg: String,
    // cipher
    pub secret: [i64; 4],
    pub log: Vec<(String, i64, i64)>,
    pub cipher_solved: bool,
    // circuit
    pub cells: [CircuitCell; 9],
    pub circuit_solved: bool,
    // runes
    pub runes: [i64; 4],
    pub runes_solved: bool,
}

pub const INITIAL_CIRCUIT: [(bool, i64); 9] = [
    (true, 0),
    (false, 1),
    (true, 1),
    (false, 0),
    (true, 0),
    (false, 1),
    (true, 2),
    (false, 0),
    (true, 2),
];

impl Default for VaultState {
    fn default() -> Self {
        VaultState {
            tab: "cipher".to_string(),
            msg: "金庫の暗号装置を起動しました".to_string(),
            secret: [0, 1, 2, 3],
            log: Vec::new(),
            cipher_solved: false,
            cells: INITIAL_CIRCUIT.map(|(is_l, rot)| CircuitCell { is_l, rot }),
            circuit_solved: false,
            runes: [2, 1, 3, 2],
            runes_solved: false,
        }
    }
}

pub const RUNES: [&str; 4] = ["◈", "◇", "△", "☆"];

/// 4桁の重複なし暗号を生成（乱数列を消費）。
pub fn gen_cipher_secret(mut next: impl FnMut() -> f64) -> [i64; 4] {
    let mut digits: Vec<i64> = (0..10).collect();
    let mut out = [0i64; 4];
    for slot in out.iter_mut() {
        let idx = (next() * digits.len() as f64).floor() as usize;
        *slot = digits.remove(idx.min(digits.len() - 1));
    }
    out
}

pub fn eval_guess(secret: &[i64; 4], guess: &[i64; 4]) -> (i64, i64) {
    let mut hit = 0;
    let mut blow = 0;
    for i in 0..4 {
        if guess[i] == secret[i] {
            hit += 1;
        } else if secret.contains(&guess[i]) {
            blow += 1;
        }
    }
    (hit, blow)
}

fn circuit_ports(cell: &CircuitCell) -> [bool; 4] {
    let base: [i64; 2] = if cell.is_l { [0, 1] } else { [0, 2] };
    let mut ports = [false; 4];
    for b in base {
        ports[((b + cell.rot) % 4) as usize] = true;
    }
    ports
}

/// 導線サーキットの解錠判定（左上 IN 西 → 右下 OUT 東）。
pub fn circuit_solved(cells: &[CircuitCell; 9]) -> bool {
    if !circuit_ports(&cells[0])[3] {
        return false;
    }
    let dirs: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let opp: [usize; 4] = [2, 3, 0, 1];
    let mut seen = [false; 9];
    let mut stack = vec![0usize];
    seen[0] = true;
    while let Some(cur) = stack.pop() {
        let (cx, cy) = ((cur % 3) as i64, (cur / 3) as i64);
        let ports = circuit_ports(&cells[cur]);
        for d in 0..4 {
            if !ports[d] {
                continue;
            }
            let (nx, ny) = (cx + dirs[d].0, cy + dirs[d].1);
            if !(0..=2).contains(&nx) || !(0..=2).contains(&ny) {
                continue;
            }
            let ni = (ny * 3 + nx) as usize;
            if seen[ni] {
                continue;
            }
            if circuit_ports(&cells[ni])[opp[d]] {
                seen[ni] = true;
                stack.push(ni);
            }
        }
    }
    seen[8] && circuit_ports(&cells[8])[1]
}

const VA_BTN: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:12px;cursor:pointer";
const VA_TAB_ON: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid #c59bff;background:rgba(170,120,255,0.32);color:#fff;font-size:12px;font-weight:700;cursor:pointer";

pub fn vault_html(st: &VaultState, clears: usize) -> String {
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;flex-wrap:wrap\">\
         <strong style=\"font-size:15px\">🔐 古代秘宝・暗号金庫</strong>\
         <span style=\"font-size:12px;color:#cfaeff\">解錠実績 {} 回</span><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>\
         <div style=\"display:flex;gap:8px;margin-top:10px;flex-wrap:wrap\">\
         <button type=\"button\" data-wb-act=\"vault-tab\" data-wb-arg=\"cipher\" style=\"{}\">4桁暗号デコード</button>\
         <button type=\"button\" data-wb-act=\"vault-tab\" data-wb-arg=\"circuit\" style=\"{}\">導線サーキット</button>\
         <button type=\"button\" data-wb-act=\"vault-tab\" data-wb-arg=\"runes\" style=\"{}\">連動ルーン錠</button></div>",
        clears,
        VA_BTN,
        if st.tab == "cipher" { VA_TAB_ON } else { VA_BTN },
        if st.tab == "circuit" { VA_TAB_ON } else { VA_BTN },
        if st.tab == "runes" { VA_TAB_ON } else { VA_BTN }
    ));
    match st.tab.as_str() {
        "circuit" => {
            h.push_str("<p style=\"font-size:12px;color:#d5d3ea;margin:10px 0 0\">左上 IN（←）から右下 OUT（→）まで導線を回転させて接続しよう！</p>");
            h.push_str("<div style=\"display:flex;align-items:center;justify-content:center;gap:10px;margin-top:12px\"><span style=\"font-size:12px;color:#80e8ff;font-weight:700\">IN →</span><div style=\"display:grid;grid-template-columns:repeat(3,62px);gap:6px\">");
            for (i, cell) in st.cells.iter().enumerate() {
                let (path, color) = if cell.is_l {
                    (
                        "M 20 0 L 20 20 L 40 20",
                        if st.circuit_solved {
                            "#7be495"
                        } else {
                            "#ffd86b"
                        },
                    )
                } else {
                    ("", "")
                };
                let svg_inner = if cell.is_l {
                    format!("<path d=\"{}\" stroke=\"{}\" stroke-width=\"6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />", path, color)
                } else {
                    format!(
                        "<line x1=\"20\" y1=\"0\" x2=\"20\" y2=\"40\" stroke=\"{}\" stroke-width=\"6\" stroke-linecap=\"round\" />",
                        if st.circuit_solved { "#7be495" } else { "#80d4ff" }
                    )
                };
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"vault-circuit\" data-wb-arg=\"{}\" style=\"width:62px;height:62px;border-radius:10px;cursor:pointer;{}\"{}>\
                     <svg width=\"44\" height=\"44\" viewBox=\"0 0 40 40\" style=\"transform:rotate({}deg);transition:transform 120ms\">{}</svg></button>",
                    i,
                    if st.circuit_solved {
                        "border:2px solid #7be495;background:rgba(123,228,149,0.16)"
                    } else {
                        "border:1px solid rgba(255,255,255,0.28);background:rgba(255,255,255,0.07)"
                    },
                    if st.circuit_solved { " disabled" } else { "" },
                    cell.rot * 90,
                    svg_inner
                ));
            }
            h.push_str("</div><span style=\"font-size:12px;color:#ffd84d;font-weight:700\">→ OUT</span></div>");
            h.push_str(&format!(
                "<div style=\"text-align:right;margin-top:10px\"><button type=\"button\" data-wb-act=\"vault-circuit-reset\" style=\"{}\">リセット</button></div>",
                VA_BTN
            ));
        }
        "runes" => {
            h.push_str("<p style=\"font-size:12px;color:#d5d3ea;margin:10px 0 0\">ボタンを押すと<strong>そのリングと右隣（循環）</strong>が同時に1段階回転！ 全て「◈」に揃えよう。</p>");
            h.push_str(
                "<div style=\"display:flex;gap:8px;justify-content:center;margin-top:14px\">",
            );
            for (i, v) in st.runes.iter().enumerate() {
                let zero = *v == 0;
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"vault-rune\" data-wb-arg=\"{}\" style=\"width:64px;height:64px;border-radius:12px;font-size:26px;cursor:pointer;{}\"{}>{}</button>",
                    i,
                    if zero {
                        "border:2px solid #ffd84d;background:rgba(255,216,77,0.18);color:#ffd84d"
                    } else {
                        "border:1px solid rgba(255,255,255,0.28);background:rgba(255,255,255,0.08);color:#eef"
                    },
                    if st.runes_solved { " disabled" } else { "" },
                    RUNES[(*v as usize) % 4]
                ));
            }
            h.push_str("</div>");
            h.push_str(&format!(
                "<div style=\"text-align:right;margin-top:10px\"><button type=\"button\" data-wb-act=\"vault-runes-reset\" style=\"{}\">リセット</button></div>",
                VA_BTN
            ));
        }
        _ => {
            h.push_str("<p style=\"font-size:12px;color:#d5d3ea;margin:10px 0 0\">重複しない4桁の暗号を推理しよう（例: 1234）</p>");
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;margin-top:10px\">\
                 <input data-wb-vault-guess type=\"text\" inputmode=\"numeric\" maxlength=\"4\" placeholder=\"0123\" style=\"flex:1;padding:6px 10px;border-radius:8px;font-size:16px;letter-spacing:0.25em\" />\
                 <button type=\"button\" data-wb-act=\"vault-check\" style=\"min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(110,195,145,0.35);color:#fff;font-size:12px;font-weight:700;cursor:pointer\"{}>照合</button>\
                 <button type=\"button\" data-wb-act=\"vault-new\" style=\"{}\">新規問題</button></div>",
                if st.cipher_solved { " disabled" } else { "" },
                VA_BTN
            ));
            if !st.log.is_empty() {
                h.push_str("<div style=\"display:flex;flex-direction:column;gap:4px;max-height:130px;overflow-y:auto;margin-top:10px\">");
                for (guess, hit, blow) in &st.log {
                    h.push_str(&format!(
                        "<div style=\"display:flex;gap:8px;padding:4px 10px;border-radius:7px;background:rgba(255,255,255,0.06);font-size:12px\"><span style=\"letter-spacing:0.2em;font-weight:700\">{}</span><span style=\"flex:1\"></span><span><span style=\"color:#ffd84d\">{} HIT</span> / <span style=\"color:#79c8ff\">{} BLOW</span></span></div>",
                        esc(guess),
                        hit,
                        blow
                    ));
                }
                h.push_str("</div>");
            }
        }
    }
    h.push_str(&format!(
        "<p role=\"status\" style=\"margin-top:10px;font-size:12px;color:#b9e8ff\">{}</p>",
        esc(&st.msg)
    ));
    h
}

// ---------------------------------------------------------------------------
// 射的（WorldBoxShootingPanel.tsx）
// ---------------------------------------------------------------------------

pub const SHOOT_ROUND_SEC: f64 = 30.0;
pub const SHOOT_CLIP_SIZE: i64 = 6;

#[derive(Clone)]
pub struct ShootTarget {
    pub id: u64,
    pub rail: usize,
    pub kind: &'static str,
    pub emoji: &'static str,
    pub points: i64,
    pub x: f64,
    pub dir: f64,
    pub speed: f64,
}

pub struct ShootingState {
    pub phase: String,
    pub score: i64,
    pub combo: i64,
    pub ammo: i64,
    pub time_left: f64,
    pub targets: Vec<ShootTarget>,
    pub feedback: String,
    pub next_id: u64,
    pub spawn_acc: f64,
}

impl Default for ShootingState {
    fn default() -> Self {
        ShootingState {
            phase: "ready".to_string(),
            score: 0,
            combo: 0,
            ammo: SHOOT_CLIP_SIZE,
            time_left: SHOOT_ROUND_SEC,
            targets: Vec::new(),
            feedback: "「スタート」で30秒間の射的スタート！".to_string(),
            next_id: 1,
            spawn_acc: 0.0,
        }
    }
}

fn shoot_spawn(rail: usize, x: f64, next: &mut impl FnMut() -> f64) -> ShootTarget {
    let roll = next();
    let (kind, emoji, points) = match rail {
        0 => {
            if roll < 0.45 {
                ("crown", "👑", 180)
            } else if roll < 0.8 {
                ("lantern", "🏮", 110)
            } else {
                ("bomb", "💣", -120)
            }
        }
        1 => {
            if roll < 0.45 {
                ("doll", "🧸", 90)
            } else if roll < 0.82 {
                ("lantern", "🏮", 110)
            } else {
                ("bomb", "💣", -120)
            }
        }
        _ => {
            if roll < 0.65 {
                ("duck", "🦆", 70)
            } else if roll < 0.85 {
                ("doll", "🧸", 90)
            } else {
                ("bomb", "💣", -120)
            }
        }
    };
    let dir = if rail == 1 { -1.0 } else { 1.0 };
    let base_speed = [34.0, 25.0, 19.0][rail];
    ShootTarget {
        id: 0,
        rail,
        kind,
        emoji,
        points,
        x,
        dir,
        speed: base_speed + next() * 12.0,
    }
}

pub fn shooting_start(st: &mut ShootingState, next: &mut impl FnMut() -> f64) {
    st.phase = "playing".to_string();
    st.score = 0;
    st.combo = 0;
    st.ammo = SHOOT_CLIP_SIZE;
    st.time_left = SHOOT_ROUND_SEC;
    st.targets.clear();
    st.spawn_acc = 0.0;
    for rail in 0..3 {
        for k in 0..2 {
            let mut t = shoot_spawn(rail, 20.0 + k as f64 * 45.0, next);
            t.id = st.next_id;
            st.next_id += 1;
            st.targets.push(t);
        }
    }
    st.feedback = "的をクリック！ 💣爆弾は減点 / 弾切れ時はリロード！".to_string();
}

/// 1フレーム分進める。終了したら true（onRoundFinish 呼び出し用）。
pub fn shooting_step(st: &mut ShootingState, dt: f64, next: &mut impl FnMut() -> f64) -> bool {
    if st.phase != "playing" {
        return false;
    }
    let dt = dt.min(0.08);
    for t in st.targets.iter_mut() {
        t.x += t.dir * t.speed * dt;
    }
    st.targets.retain(|t| t.x >= -14.0 && t.x <= 114.0);
    st.spawn_acc += dt;
    while st.spawn_acc >= 0.65 {
        st.spawn_acc -= 0.65;
        if st.targets.len() < 9 {
            let rail = (next() * 3.0).floor() as usize % 3;
            let dir = if rail == 1 { -1.0 } else { 1.0 };
            let x = if dir > 0.0 { -8.0 } else { 108.0 };
            let mut t = shoot_spawn(rail, x, next);
            t.id = st.next_id;
            st.next_id += 1;
            st.targets.push(t);
        }
    }
    st.time_left -= dt;
    if st.time_left <= 0.0 {
        st.time_left = 0.0;
        st.phase = "done".to_string();
        return true;
    }
    false
}

pub fn shooting_rank(score: i64) -> &'static str {
    if score >= 2200 {
        "S"
    } else if score >= 1400 {
        "A"
    } else if score >= 750 {
        "B"
    } else {
        "C"
    }
}

const SHOOT_BTN: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:12px;cursor:pointer";

pub fn shooting_html(st: &ShootingState, best_score: i64) -> String {
    let playing = st.phase == "playing";
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;flex-wrap:wrap\">\
         <strong style=\"font-size:15px\">🎯 縁日カーニバル射的場</strong>\
         <span style=\"font-size:12px;color:#ffd88a\">最高 {} 点</span><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        fmt_num(best_score),
        SHOOT_BTN
    ));
    let ammo_str = format!(
        "{}{}",
        "●".repeat(st.ammo.max(0) as usize),
        "○".repeat((SHOOT_CLIP_SIZE - st.ammo).max(0) as usize)
    );
    h.push_str(&format!(
        "<div style=\"display:flex;gap:12px;align-items:center;font-size:13px;margin-top:10px;flex-wrap:wrap\">\
         <span>⏱ 残り {}s</span><span>🏆 得点 {}</span><span>🔥 コンボ {}</span><span>🍾 残弾 {}</span>{}</div>",
        st.time_left.ceil() as i64,
        st.score,
        st.combo,
        ammo_str,
        if playing {
            format!(
                "<button type=\"button\" data-wb-act=\"shoot-reload\" style=\"{}\">🔄 リロード</button>",
                if st.ammo == 0 {
                    "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,180,50,0.85);color:#111;font-size:12px;cursor:pointer"
                } else {
                    SHOOT_BTN
                }
            )
        } else {
            String::new()
        }
    ));
    let mut rails = String::new();
    for rail in 0..3 {
        rails.push_str(&format!(
            "<div style=\"position:absolute;left:0;right:0;top:{}px;height:6px;background:rgba(180,125,75,0.55);border-top:1px solid rgba(255,220,170,0.25)\"></div>",
            52 + rail * 62
        ));
    }
    let mut targets = String::new();
    for t in &st.targets {
        let bg = match t.kind {
            "crown" => "rgba(255,210,60,0.25)",
            "bomb" => "rgba(220,60,60,0.22)",
            _ => "rgba(255,255,255,0.12)",
        };
        targets.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"shoot-hit\" data-wb-arg=\"{}\" style=\"position:absolute;width:40px;height:40px;border-radius:10px;border:1px solid rgba(255,255,255,0.22);padding:0;left:{}%;top:{}px;transform:translateX(-50%);font-size:22px;background:{};cursor:pointer\">{}</button>",
            t.id,
            t.x,
            16 + t.rail * 62,
            bg,
            t.emoji
        ));
    }
    let overlay = if !playing {
        let inner = if st.phase == "done" {
            format!(
                "<div style=\"text-align:center\"><p style=\"font-size:18px;font-weight:800;color:#ffd84d;margin:0\">タイムアップ！ ランク {}</p><p style=\"font-size:14px;margin:6px 0 0\">最終スコア：{} 点</p></div>",
                shooting_rank(st.score),
                st.score
            )
        } else {
            "<p style=\"font-size:13px;color:#ffe3ba;margin:0\">王冠👑=180 / 提灯🏮=110 / 人形🧸=90 / アヒル🦆=70 / 爆弾💣=-120</p>".to_string()
        };
        format!(
            "<div data-wb-act=\"shoot-overlay\" style=\"position:absolute;inset:0;background:rgba(8,10,16,0.78);display:flex;flex-direction:column;gap:12px;align-items:center;justify-content:center\">{}\
             <button type=\"button\" data-wb-act=\"shoot-start\" style=\"background:linear-gradient(135deg,#f07b3f,#d94a38);padding:8px 20px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);color:#fff;font-weight:800;cursor:pointer\">{}</button></div>",
            inner,
            if st.phase == "done" { "もう一回遊ぶ" } else { "スタート！" }
        )
    } else {
        String::new()
    };
    h.push_str(&format!(
        "<div data-wb-shoot-field style=\"position:relative;height:210px;border-radius:12px;background:linear-gradient(180deg,#271a1a,#3a231c);border:2px solid rgba(255,190,120,0.35);margin-top:10px;{}\">{}{}{}</div>\
         <p style=\"color:#f6d7a7;font-size:12px;margin-top:8px\">{}</p>",
        if playing { "cursor:crosshair" } else { "" },
        rails,
        targets,
        overlay,
        esc(&st.feedback)
    ));
    h
}

// ---------------------------------------------------------------------------
// ジュークボックス（WorldBoxJukeboxPanel.tsx）
// ---------------------------------------------------------------------------

pub const JUKE_PITCH_NAMES: [&str; 5] = ["C5", "A4", "G4", "E4", "C4"];
pub const JUKE_PITCH_FREQS: [f64; 5] = [523.25, 440.0, 392.0, 329.63, 261.63];

pub struct JukePreset {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    pub bpm: i64,
    pub wave: &'static str,
    pub grid: [[bool; 8]; 5],
}

const fn grid(rows: [&str; 5]) -> [[bool; 8]; 5] {
    let mut out = [[false; 8]; 5];
    let mut r = 0;
    while r < 5 {
        let bytes = rows[r].as_bytes();
        let mut c = 0;
        while c < 8 {
            out[r][c] = bytes[c] == b'1';
            c += 1;
        }
        r += 1;
    }
    out
}

pub const JUKE_PRESETS: [JukePreset; 4] = [
    JukePreset {
        id: "parade",
        title: "スターライト・パレード",
        sub: "遊園地＆中央アトリウムの華やかなテーマ曲",
        bpm: 128,
        wave: "triangle",
        grid: grid(["00100101", "01001010", "10010000", "00000010", "10001000"]),
    },
    JukePreset {
        id: "carousel",
        title: "時計仕掛けのメリーゴーランド",
        sub: "デパート吹抜に響くオルゴール調ワルツ",
        bpm: 110,
        wave: "sine",
        grid: grid(["00100010", "01010100", "10001001", "00100000", "10000010"]),
    },
    JukePreset {
        id: "underground",
        title: "深夜の地下モール",
        sub: "バックヤードと秘密通路のミステリアスなビート",
        bpm: 102,
        wave: "square",
        grid: grid(["00010000", "00100100", "01000010", "10001001", "10101000"]),
    },
    JukePreset {
        id: "mystery",
        title: "霧の秘宝迷宮",
        sub: "VIPラウンジ＆秘密書庫で流れるレトロ電子音",
        bpm: 140,
        wave: "sawtooth",
        grid: grid(["10010101", "01001010", "00100001", "10000100", "00101000"]),
    },
];

pub struct JukeboxState {
    pub preset: String,
    pub bpm: i64,
    pub wave: String,
    pub grid: [[bool; 8]; 5],
    pub playing: bool,
    pub step: usize,
    pub last_step_ms: f64,
}

impl Default for JukeboxState {
    fn default() -> Self {
        let p = &JUKE_PRESETS[0];
        JukeboxState {
            preset: p.id.to_string(),
            bpm: p.bpm,
            wave: p.wave.to_string(),
            grid: p.grid,
            playing: false,
            step: 0,
            last_step_ms: 0.0,
        }
    }
}

pub fn juke_interval_ms(bpm: i64) -> f64 {
    (60000.0 / bpm as f64 / 2.0).round().max(90.0)
}

const JKB_BTN: &str = "min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;font-size:12px;cursor:pointer";

pub fn jukebox_html(st: &JukeboxState) -> String {
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center\">\
         <strong style=\"font-size:15px\">🎵 スターライト・ジュークボックス</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        JKB_BTN
    ));
    h.push_str(
        "<div style=\"display:grid;grid-template-columns:1fr 1fr;gap:8px;margin-top:10px\">",
    );
    for p in JUKE_PRESETS {
        let on = st.preset == p.id;
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"juke-preset\" data-wb-arg=\"{}\" style=\"text-align:left;padding:6px 10px;border-radius:9px;cursor:pointer;{}\">\
             <span style=\"display:block;font-size:12px;font-weight:700\">{}</span><span style=\"display:block;font-size:10px;color:#bcc5dc\">{}</span></button>",
            p.id,
            if on {
                "border:1px solid #7cc0ff;background:rgba(95,165,255,0.28);color:#fff"
            } else {
                "border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);color:#fff"
            },
            esc(p.title),
            esc(p.sub)
        ));
    }
    h.push_str("</div>");
    h.push_str(&format!(
        "<div style=\"display:flex;gap:8px;align-items:center;margin-top:12px;flex-wrap:wrap\">\
         <button type=\"button\" data-wb-act=\"juke-toggle\" style=\"min-height:34px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);color:#fff;font-size:12px;font-weight:700;cursor:pointer;background:{}\">{}</button>\
         <label style=\"font-size:12px\">BPM {} <input data-wb-juke-bpm type=\"range\" min=\"84\" max=\"168\" value=\"{}\" /></label>\
         <select data-wb-juke-wave style=\"min-height:34px;border-radius:9px\">\
         <option value=\"triangle\"{}>オルゴール (Triangle)</option><option value=\"sine\"{}>ベル (Sine)</option><option value=\"square\"{}>レトロ8bit (Square)</option><option value=\"sawtooth\"{}>シンセ (Sawtooth)</option></select>\
         <button type=\"button\" data-wb-act=\"juke-clear\" style=\"{}\">クリア</button></div>\
         <p style=\"font-size:11px;color:#b7c0d8;margin:8px 0 0\">ライブ・8ステップ・シーケンサー（マスをクリックして自由にアレンジ可能）</p>",
        if st.playing { "rgba(235,85,105,0.85)" } else { "rgba(70,185,125,0.85)" },
        if st.playing { "⏹ 停止" } else { "▶ 再生" },
        st.bpm,
        st.bpm,
        if st.wave == "triangle" { " selected" } else { "" },
        if st.wave == "sine" { " selected" } else { "" },
        if st.wave == "square" { " selected" } else { "" },
        if st.wave == "sawtooth" { " selected" } else { "" },
        JKB_BTN
    ));
    for (row, name) in JUKE_PITCH_NAMES.iter().enumerate() {
        h.push_str("<div style=\"display:grid;grid-template-columns:34px repeat(8,1fr);gap:4px;align-items:center;margin-top:4px\">");
        h.push_str(&format!(
            "<span style=\"font-size:11px;color:#9eb2d6;font-weight:700\">{}</span>",
            name
        ));
        for col in 0..8 {
            let on = st.grid[row][col];
            let is_step_col = st.playing && col == st.step;
            let bg = if on {
                if is_step_col {
                    "#ffd23e"
                } else {
                    "#56b4ff"
                }
            } else if is_step_col {
                "rgba(255,210,62,0.16)"
            } else {
                "rgba(255,255,255,0.06)"
            };
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"juke-cell\" data-wb-arg=\"{}|{}\" aria-label=\"{} step{}\" style=\"height:28px;border-radius:6px;cursor:pointer;background:{};border:{} solid rgba(255,255,255,0.16)\"></button>",
                row,
                col,
                name,
                col + 1,
                bg,
                if is_step_col { "2px" } else { "1px" }
            ));
        }
        h.push_str("</div>");
    }
    h
}

// ---------------------------------------------------------------------------
// ピアノ（WorldBoxPianoPanel.tsx）
// ---------------------------------------------------------------------------

pub const PIANO_WHITES: [i32; 15] = [-12, -10, -8, -7, -5, -3, -1, 0, 2, 4, 5, 7, 9, 11, 12];
pub const PIANO_BLACKS: [(i32, usize); 10] = [
    (-11, 0),
    (-9, 1),
    (-6, 3),
    (-4, 4),
    (-2, 5),
    (1, 7),
    (3, 8),
    (6, 10),
    (8, 11),
    (10, 12),
];

pub fn piano_key_to_semi(key: &str) -> Option<i32> {
    Some(match key {
        "z" => -12,
        "s" => -11,
        "x" => -10,
        "d" => -9,
        "c" => -8,
        "v" => -7,
        "g" => -6,
        "b" => -5,
        "h" => -4,
        "n" => -3,
        "j" => -2,
        "m" => -1,
        "," => 0,
        "q" => 0,
        "2" => 1,
        "w" => 2,
        "3" => 3,
        "e" => 4,
        "r" => 5,
        "5" => 6,
        "t" => 7,
        "6" => 8,
        "y" => 9,
        "7" => 10,
        "u" => 11,
        "i" => 12,
        _ => return None,
    })
}

pub fn piano_semi_label(semi: i32) -> &'static str {
    match semi {
        -12 => "Z",
        -11 => "S",
        -10 => "X",
        -9 => "D",
        -8 => "C",
        -7 => "V",
        -6 => "G",
        -5 => "B",
        -4 => "H",
        -3 => "N",
        -2 => "J",
        -1 => "M",
        0 => "Q",
        1 => "2",
        2 => "W",
        3 => "3",
        4 => "E",
        5 => "R",
        6 => "5",
        7 => "T",
        8 => "6",
        9 => "Y",
        10 => "7",
        11 => "U",
        12 => "I",
        _ => "",
    }
}

#[derive(Default)]
pub struct PianoState {
    pub pressed: Vec<(i32, f64)>,
    pub pedal: bool,
}

pub fn piano_html(st: &PianoState, now_ms: f64) -> String {
    let is_pressed = |semi: i32| {
        st.pressed
            .iter()
            .any(|(s, until)| *s == semi && now_ms < *until)
    };
    let white_w = 100.0 / 15.0;
    let mut whites = String::new();
    for semi in PIANO_WHITES {
        let on = is_pressed(semi);
        whites.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"piano-key\" data-wb-arg=\"{}\" style=\"flex:1;height:100%;border-radius:0 0 6px 6px;border:1px solid rgba(0,0,0,0.25);cursor:pointer;position:relative;background:{}\">\
             <span style=\"position:absolute;left:0;right:0;bottom:4px;font-size:10px;font-weight:700;color:rgba(90,70,20,0.55)\">{}</span></button>",
            semi,
            if on { "#ffd23e" } else { "#f4eedd" },
            piano_semi_label(semi)
        ));
    }
    let mut blacks = String::new();
    for (semi, after) in PIANO_BLACKS {
        let on = is_pressed(semi);
        let left = (after as f64 + 1.0) * white_w - white_w * 0.31;
        let width = white_w * 0.62;
        blacks.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"piano-key\" data-wb-arg=\"{}\" style=\"position:absolute;top:0;height:58%;border-radius:0 0 5px 5px;border:1px solid rgba(0,0,0,0.5);cursor:pointer;left:{}%;width:{}%;background:{}\">\
             <span style=\"position:absolute;left:0;right:0;bottom:3px;font-size:9px;color:rgba(255,255,255,0.5)\">{}</span></button>",
            semi,
            left,
            width,
            if on { "#ffd23e" } else { "#17171f" },
            piano_semi_label(semi)
        ));
    }
    format!(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong style=\"font-size:14px\">ピアノ</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:36px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.1);color:#fff;font-size:13px;cursor:pointer\">閉じる</button></div>\
         <div style=\"position:relative;height:148px;display:flex;gap:2px;margin-top:8px;touch-action:none\">{}{}</div>\
         <button type=\"button\" data-wb-act=\"piano-pedal\" aria-pressed=\"{}\" style=\"display:block;width:62%;margin:10px auto 0;min-height:34px;border-radius:9px;cursor:pointer;{}\">ペダル（Space）</button>",
        whites,
        blacks,
        st.pedal,
        if st.pedal {
            "border:1px solid #ffd23e;background:rgba(255,210,62,0.85);color:#17171f"
        } else {
            "border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.08);color:#fff"
        }
    )
}

// ---------------------------------------------------------------------------
// 小パネル群（掲示板・屋台・看板・要塞化・種ピッカー・コンテナ・通報）
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct BoardState {
    pub posts: Vec<Value>,
    pub msg: Option<String>,
    pub loaded: bool,
}

pub fn board_html(st: &BoardState, logged_in: bool, fmt_dt: &dyn Fn(f64) -> String) -> String {
    let mut h = String::from(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>掲示板</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    if st.posts.is_empty() {
        h.push_str("<p style=\"font-size:13px;opacity:0.7\">まだ投稿がありません</p>");
    } else {
        h.push_str("<div style=\"display:flex;flex-direction:column;gap:6px;max-height:260px;overflow-y:auto;margin-top:8px\">");
        for p in &st.posts {
            h.push_str(&format!(
                "<div style=\"font-size:13px\"><span style=\"opacity:0.6;font-size:11px\">{}</span> <strong>{}</strong> {}</div>",
                fmt_dt(jnum(p, "at").unwrap_or(0.0)),
                esc(&jstr(p, "name")),
                esc(&jstr(p, "text"))
            ));
        }
        h.push_str("</div>");
    }
    if logged_in {
        h.push_str(
            "<div style=\"display:flex;gap:8px;margin-top:10px\"><input data-wb-board-text type=\"text\" maxlength=\"120\" placeholder=\"投稿（120文字まで）\" style=\"flex:1;min-height:36px;padding:4px 8px;border-radius:8px\" />\
             <button type=\"button\" data-wb-act=\"board-post\" style=\"min-height:36px;padding:4px 12px;border-radius:9px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">投稿</button></div>",
        );
    } else {
        h.push_str("<p style=\"font-size:13px;opacity:0.7;margin-top:10px\">投稿はログイン後</p>");
    }
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:8px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// --- 屋台 ---

#[derive(Clone, PartialEq)]
pub enum StallLoad {
    Loading,
    Empty,
    Loaded(Value),
}

pub struct StallState {
    pub x: i64,
    pub y: i64,
    pub info: StallLoad,
    pub mine: bool,
    pub sel_item: Option<String>,
    pub msg: Option<String>,
}

pub fn stall_html(st: &StallState, profile: Option<&PlayerProfile>) -> String {
    let mut h = String::from(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>屋台</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    match &st.info {
        StallLoad::Loading => h.push_str("<p style=\"font-size:13px;opacity:0.75\">…</p>"),
        StallLoad::Empty => {
            h.push_str("<p style=\"font-size:13px;opacity:0.75\">出品なし</p>");
        }
        StallLoad::Loaded(stall) => {
            let item_id = jstr(stall, "itemId");
            let price = ji(stall, "price");
            let count = ji(stall, "count");
            let mine = jbool(stall, "mine");
            let icon = item_by_id(&item_id)
                .and_then(|d| d.icon())
                .map(|u| format!("<img src=\"{}\" alt=\"\" width=\"28\" height=\"28\" style=\"image-rendering:pixelated\" />", esc(&u)))
                .unwrap_or_default();
            h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px\">{}<span>{}</span><span style=\"font-size:13px\">{} コイン × {}</span><span style=\"flex:1\"></span>{}</div>",
                icon,
                esc(&jstr(stall, "name")),
                fmt_num(price),
                count,
                if mine {
                    format!("<button type=\"button\" data-wb-act=\"stall-unlist\" style=\"{}\">取り下げる</button>", GS_BTN)
                } else {
                    format!("<button type=\"button\" data-wb-act=\"stall-buy\" style=\"{}\">買う</button>", GS_BTN)
                }
            ));
        }
    }
    if let StallLoad::Empty = st.info {
        if st.mine {
            if let Some(sel) = &st.sel_item {
                let name = item_by_id(sel).map(|d| d.name).unwrap_or(sel.as_str());
                h.push_str(&format!(
                "<div style=\"display:flex;gap:8px;align-items:center;margin-top:10px;flex-wrap:wrap\"><span style=\"font-size:13px\">{}</span>\
                 <input data-wb-stall-price type=\"number\" min=\"1\" value=\"100\" style=\"width:84px;min-height:32px;padding:4px 8px;border-radius:8px\" /><span style=\"font-size:13px\">コイン ×</span>\
                 <input data-wb-stall-count type=\"number\" min=\"1\" value=\"1\" style=\"width:64px;min-height:32px;padding:4px 8px;border-radius:8px\" />\
                 <button type=\"button\" data-wb-act=\"stall-list\" style=\"{}\">出す</button></div>",
                esc(name),
                GS_BTN
            ));
                let _ = profile;
            } else {
                h.push_str("<p style=\"font-size:12px;opacity:0.7\">かばんの品を選んでから開くと出品できます</p>");
            }
        }
    }
    if let Some(m) = &st.msg {
        h.push_str(&format!(
            "<p role=\"status\" style=\"font-size:13px;margin:8px 0 0\">{}</p>",
            esc(m)
        ));
    }
    h
}

// --- 要塞化 ---

pub struct FortifyState {
    pub x: i64,
    pub y: i64,
    pub item_id: String,
    pub fort: i64,
    pub gate_access: Option<String>,
}

pub const ACCESS_SCOPES: [(&str, &str); 3] = [
    ("public", "全員"),
    ("union", "ユニオン"),
    ("owner", "自分のみ"),
];

pub fn fortify_html(st: &FortifyState) -> String {
    let def = item_by_id(&st.item_id);
    let name = def.map(|d| d.name).unwrap_or(st.item_id.as_str());
    let icon = def
        .and_then(|d| d.icon())
        .map(|u| format!("<img src=\"{}\" alt=\"\" width=\"28\" height=\"28\" style=\"image-rendering:pixelated\" />", esc(&u)))
        .unwrap_or_default();
    let maxed = st.fort >= crate::wb_tiles::FORTIFY_MAX_BONUS;
    let mut h = format!(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>要塞化</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>\
         <div style=\"display:flex;gap:8px;align-items:center;margin-top:10px\">{}<span>{}</span><span style=\"font-size:13px\">耐久 +{}</span></div>\
         <div style=\"margin-top:10px\"><button type=\"button\" data-wb-act=\"fortify-up\" style=\"{}\"{}>{}</button></div>",
        icon,
        esc(name),
        st.fort,
        GS_BTN,
        if maxed { " disabled" } else { "" },
        if maxed {
            "上限".to_string()
        } else {
            format!(
                "強化 +{}（{}コイン）",
                crate::wb_tiles::FORTIFY_HP_STEP,
                crate::wb_tiles::FORTIFY_COST
            )
        }
    );
    if crate::wb_items::is_gate_item(&st.item_id) {
        h.push_str("<div style=\"display:flex;gap:8px;align-items:center;margin-top:12px\"><span style=\"font-size:13px\">開閉権限</span>");
        for (scope, label) in ACCESS_SCOPES {
            let on = st.gate_access.as_deref() == Some(scope);
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"fortify-access\" data-wb-arg=\"{}\" style=\"{}\">{}</button>",
                scope,
                if on { CD_TAB_ON } else { GS_BTN },
                label
            ));
        }
        h.push_str("</div>");
    }
    h
}

// --- 種ピッカー ---

pub fn seed_picker_html(profile: &PlayerProfile) -> String {
    let mut h = String::from(
        "<div style=\"display:flex;gap:8px;align-items:center\"><strong>種を選ぶ</strong><span style=\"flex:1\"></span>\
         <button type=\"button\" data-wb-act=\"panel-close\" style=\"min-height:32px;padding:2px 10px;border-radius:8px;border:1px solid rgba(255,255,255,0.35);background:rgba(255,255,255,0.12);color:#fff;cursor:pointer\">閉じる</button></div>",
    );
    let mut any = false;
    h.push_str(&format!(
        "<div style=\"margin-top:10px\">{}</div>",
        grid_open()
    ));
    for c in crate::wb_items::CROPS {
        let have = profile.items.get(c.seed_id).copied().unwrap_or(0);
        if have <= 0 {
            continue;
        }
        any = true;
        h.push_str(&slot_html(
            c.seed_id,
            Some(have),
            None,
            false,
            false,
            "seed-pick",
            c.seed_id,
        ));
    }
    h.push_str("</div>");
    if !any {
        h.push_str("<p style=\"font-size:13px;opacity:0.75\">種がない</p>");
    }
    h
}

// --- コンテナ ---

pub struct ContainerState {
    pub x: i64,
    pub y: i64,
    pub space: String,
    pub item_id: String,
    pub slots: Vec<Option<(String, i64)>>,
    pub access: String,
    pub mine: bool,
    pub held: Option<(String, usize)>,
}

pub fn container_slots_html(
    slots: &[Option<(String, i64)>],
    held: &Option<(String, usize)>,
    side: &str,
) -> String {
    let mut h =
        String::from("<div style=\"display:grid;grid-template-columns:repeat(5,48px);gap:8px\">");
    for (i, slot) in slots.iter().enumerate() {
        let selected = held
            .as_ref()
            .map(|(s, idx)| s == side && *idx == i)
            .unwrap_or(false);
        match slot {
            Some((id, c)) => {
                h.push_str(&slot_html(
                    id,
                    Some(*c),
                    None,
                    selected,
                    false,
                    "cont-slot",
                    &format!("{side}|{i}"),
                ));
            }
            None => {
                h.push_str(&format!(
                    "<button type=\"button\" data-wb-act=\"cont-slot\" data-wb-arg=\"{}|{}\" style=\"width:48px;height:48px;border-radius:10px;border:1px solid {};background:rgba(255,255,255,0.03);cursor:pointer\"></button>",
                    side,
                    i,
                    if selected { "rgba(255,210,62,0.85)" } else { "rgba(255,255,255,0.18)" }
                ));
            }
        }
    }
    h.push_str("</div>");
    h
}

pub fn profile_slots_as_container(
    slots: &[crate::wb_profile::ItemSlot],
) -> Vec<Option<(String, i64)>> {
    slots
        .iter()
        .map(|s| s.as_ref().map(|d| (d.id.clone(), d.count)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cipher_eval() {
        let secret = [4, 9, 2, 7];
        assert_eq!(eval_guess(&secret, &[4, 9, 2, 7]), (4, 0));
        assert_eq!(eval_guess(&secret, &[9, 4, 7, 2]), (0, 4));
        assert_eq!(eval_guess(&secret, &[4, 1, 2, 3]), (2, 0));
    }

    #[test]
    fn circuit_initial_unsolved_and_rotation() {
        let cells: [CircuitCell; 9] = INITIAL_CIRCUIT.map(|(is_l, rot)| CircuitCell { is_l, rot });
        assert!(!circuit_solved(&cells));
    }

    #[test]
    fn hand_total_aces() {
        let hand = vec![
            serde_json::json!({"suit":"spade","rank":1}),
            serde_json::json!({"suit":"heart","rank":13}),
        ];
        assert_eq!(hand_total(&hand), 21);
        let hand2 = vec![
            serde_json::json!({"suit":"spade","rank":1}),
            serde_json::json!({"suit":"heart","rank":1}),
            serde_json::json!({"suit":"club","rank":9}),
        ];
        assert_eq!(hand_total(&hand2), 21);
    }

    #[test]
    fn win_tier_thresholds() {
        assert_eq!(win_tier(0, 100), 0);
        assert_eq!(win_tier(100, 100), 1);
        assert_eq!(win_tier(200, 100), 2);
        assert_eq!(win_tier(1000, 100), 3);
        assert_eq!(win_tier(5000, 100), 4);
    }

    #[test]
    fn fmt_num_grouping() {
        assert_eq!(fmt_num(1234567), "1,234,567");
        assert_eq!(fmt_num(-500), "-500");
        assert_eq!(fmt_num(0), "0");
    }
}
