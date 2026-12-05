//! WORLD BOX のプレイヤープロフィール（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/profile.ts（798 行）を完全移植。
//! 空腹度と steal のクールダウン時刻に、インベントリ（ホットバー5枠＝
//! すぐ使う手持ち、ストレージ10枠＝持ち歩く裏の手持ち。マイクラ式）を
//! 加えたもの。所持金の正は AGO コイン本体（ブリッジ側）であり、coins
//! フィールドは旧ローカル残高の互換のため読み込みだけ許容し、ロジック・
//! 表示では一切使わない。items フィールドは「スロット＋あふれ分」の
//! 集計ビューとして常に同期される。

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::wb_items::{item_by_id, ItemDef, ToolKind, ITEMS};

/// 冒険役職 ID（プロフィールが所有する。規則は roles 側）。
pub const ADVENTURE_ROLE_IDS: &[&str] = &[
    "free",
    "blade",
    "guard",
    "scout",
    "miner",
    "medic",
    "teleporter",
];
/// 守護の最大 HP ボーナス。
pub const GUARD_HP_BONUS: i64 = 20;
/// 薬師の回復アイテム倍率。
pub const MEDIC_HEAL_MULT: f64 = 1.5;

/// 役職込みの最大 HP。
pub fn max_hp_for(profile: &PlayerProfile) -> i64 {
    HP_MAX
        + if profile.role == "guard" {
            GUARD_HP_BONUS
        } else {
            0
        }
}

pub fn is_adventure_role_id(v: &str) -> bool {
    ADVENTURE_ROLE_IDS.contains(&v)
}

/// 空腹度の上限（0〜100）。
pub const HUNGER_MAX: i64 = 100;
/// プレイヤー HP の上限。
pub const HP_MAX: i64 = 100;

/// 状態異常の種類。poison は時間で HP が減り、解毒で消える。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusKind {
    Poison,
    Warm,
    Alert,
}

impl StatusKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            StatusKind::Poison => "poison",
            StatusKind::Warm => "warm",
            StatusKind::Alert => "alert",
        }
    }
    pub fn from_str(s: &str) -> Option<StatusKind> {
        Some(match s {
            "poison" => StatusKind::Poison,
            "warm" => StatusKind::Warm,
            "alert" => StatusKind::Alert,
            _ => return None,
        })
    }
}

/// 状態異常1件（終了時刻つき）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StatusEffect {
    pub kind: StatusKind,
    pub until: i64,
}

/// ワールド座標のリスポーン候補（タイル単位の浮動小数）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RespawnPoint {
    pub x: f64,
    pub y: f64,
}

/// 旧ローカル残高の初期値（互換のためだけに残す。実残高はブリッジ側）。
pub const STARTING_COINS: i64 = 100;
/// ホットバーの枠数（すぐ使える手持ち）。
pub const HOTBAR_SLOTS: usize = 5;
/// ストレージの枠数（持ち歩く裏の手持ち）。
pub const STORAGE_SLOTS: usize = 10;
/// 1枠に積める最大数。
pub const STACK_MAX: i64 = 99;

/// インベントリの1枠。空きは None。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ItemSlotData {
    pub id: String,
    pub count: i64,
}
pub type ItemSlot = Option<ItemSlotData>;

#[derive(Clone, PartialEq, Debug)]
pub struct PlayerProfile {
    /// 廃止: 旧ローカル残高。読み込み互換のためだけに保持し、使わない。
    pub coins: i64,
    pub hunger: f64,
    /// プレイヤー HP（0〜HP_MAX）。0 で死亡し、死亡処理は vitals 側。
    pub hp: f64,
    /// 状態異常（毒など）。
    pub status: Vec<StatusEffect>,
    /// バイタルを最後に精算した時刻（epoch ms）。0 は未精算。
    pub vital_at: i64,
    /// 前回バイタル精算時の位置と空間（空腹の活動判定用）。
    pub vital_x: Option<f64>,
    pub vital_y: Option<f64>,
    pub vital_space: Option<String>,
    /// ベッドで設定したリスポーン点（ワールド座標）。
    pub respawn: Option<RespawnPoint>,
    /// 最後に休憩した地点（ワールド座標）。
    pub rest_point: Option<RespawnPoint>,
    /// 最後にモブからダメージを受けた時刻（epoch ms）。
    pub last_damage_at: i64,
    /// 累計の死亡回数。
    pub deaths: i64,
    /// 集計ビュー: 全アイテムID → 総所持数（スロット＋あふれ分）。
    pub items: HashMap<String, i64>,
    /// ホットバー（すぐ使う手持ち、HOTBAR_SLOTS 枠）。
    pub hotbar: Vec<ItemSlot>,
    /// ストレージ（持ち歩く裏の手持ち、STORAGE_SLOTS 枠）。
    pub storage: Vec<ItemSlot>,
    /// 最後に steal を実行した時刻（epoch ms）。
    pub steal_actor_at: i64,
    /// 最後に steal された時刻（epoch ms）。
    pub steal_target_at: i64,
    /// アイテム版アゴトークンの変換オプ ID（変換の冪等マーカー）。
    pub token_convert_nonce: Option<String>,
    /// 変換マーカーと対になるアイテム版トークンの個数。
    pub token_convert_count: Option<i64>,
    /// 冒険役職。
    pub role: String,
    /// 一度でも役職を選んだか（転職コストの初回無料判定）。
    pub role_picked: bool,
    /// 役職ごとの熟練 XP。
    pub mastery: HashMap<String, i64>,
    /// 技ごとの最終発動時刻（epoch ms）。
    pub skill_at: HashMap<String, i64>,
    /// 守護の挑発が有効な時刻（epoch ms）。
    pub taunt_until: i64,
    /// 薬師の蘇生を使った遠征（空間 ID と時刻）。
    pub revive_mark: Option<(String, i64)>,
    /// テント（個人空間）の拡張段階 0..2。
    pub tent_tier: i64,
    /// 道具の強化レベル（アイテム ID → 0..3）。
    pub enhance: HashMap<String, i64>,
    /// 道具の残り耐久（アイテム ID → 使用中の1本の残量）。
    pub tool_hp: HashMap<String, i64>,
    /// 自分で発見した合成レシピの ID。
    pub discovered_recipes: Vec<String>,
    /// スポーン保護の終了時刻（新規プレイヤーのみ、作成時に5分）。
    pub spawn_protected_until: i64,
    /// 蘇生で戻される先（次回 sync でクライアントが適用し、サーバーが消す）。
    pub pending_teleport: Option<(String, f64, f64)>,
    /// PvP で倒された死亡通知。
    pub last_death: Option<LastDeath>,
    /// 最後に自宅（ベッド）ワープを使った時刻（epoch ms）。
    pub home_warp_at: Option<i64>,
    /// 累計の行動統計（実績・称号判定用）。
    pub stats: HashMap<String, i64>,
    /// ネームプレートに表示する装備中の称号。
    pub title: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct LastDeath {
    pub at: i64,
    pub dropped: HashMap<String, i64>,
}

fn empty_slots(size: usize) -> Vec<ItemSlot> {
    vec![None; size]
}

pub fn default_profile() -> PlayerProfile {
    PlayerProfile {
        coins: STARTING_COINS,
        hunger: HUNGER_MAX as f64,
        hp: HP_MAX as f64,
        status: Vec::new(),
        vital_at: 0,
        vital_x: None,
        vital_y: None,
        vital_space: None,
        respawn: None,
        rest_point: None,
        last_damage_at: 0,
        deaths: 0,
        items: HashMap::new(),
        hotbar: empty_slots(HOTBAR_SLOTS),
        storage: empty_slots(STORAGE_SLOTS),
        steal_actor_at: 0,
        steal_target_at: 0,
        token_convert_nonce: None,
        token_convert_count: None,
        role: "free".to_string(),
        role_picked: false,
        mastery: HashMap::new(),
        skill_at: HashMap::new(),
        taunt_until: 0,
        revive_mark: None,
        tent_tier: 0,
        enhance: HashMap::new(),
        tool_hp: HashMap::new(),
        discovered_recipes: Vec::new(),
        spawn_protected_until: 0,
        pending_teleport: None,
        last_death: None,
        home_warp_at: None,
        stats: HashMap::new(),
        title: None,
    }
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

fn clamp_int(v: Option<&Value>, min: i64, max: i64, fallback: i64) -> i64 {
    match v.and_then(as_f64) {
        Some(n) => (n.floor() as i64).clamp(min, max),
        None => fallback,
    }
}

/// HP・空腹度用の小数保持クランプ（小数第3位までで丸める）。
fn clamp_vital(v: Option<&Value>, min: f64, max: f64, fallback: f64) -> f64 {
    match v.and_then(as_f64) {
        Some(n) => (n.clamp(min, max) * 1000.0).round() / 1000.0,
        None => fallback,
    }
}

fn parse_items(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut items = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, count) in obj {
            if item_by_id(id).is_none() {
                continue; // 定義が無いアイテムは捨てる
            }
            let n = clamp_int(Some(count), 0, 9999, 0);
            if n > 0 {
                items.insert(id.clone(), n);
            }
        }
    }
    items
}

fn parse_slot(raw: &Value) -> ItemSlot {
    let obj = raw.as_object()?;
    let id = obj.get("id").and_then(|v| v.as_str())?;
    item_by_id(id)?;
    let n = clamp_int(obj.get("count"), 1, STACK_MAX, 0);
    if n > 0 {
        Some(ItemSlotData {
            id: id.to_string(),
            count: n,
        })
    } else {
        None
    }
}

/// 枠配列を読む。配列でなければ None（＝旧形式で移行が必要）。
fn parse_slots(raw: Option<&Value>, size: usize) -> Option<Vec<ItemSlot>> {
    let arr = raw.and_then(|v| v.as_array())?;
    let mut out = empty_slots(size);
    for i in 0..size.min(arr.len()) {
        out[i] = parse_slot(&arr[i]);
    }
    Some(out)
}

fn slot_total(slots: &[ItemSlot], item_id: &str) -> i64 {
    slots
        .iter()
        .filter_map(|s| s.as_ref())
        .filter(|s| s.id == item_id)
        .map(|s| s.count)
        .sum()
}

/// 集計（総数）から枠へ注ぐ（移行用）。枠に入りきらない分は集計側に
/// 「あふれ分」として残るため、総数は変わらない（ロスレス）。
fn pour_into_slots(
    totals: &HashMap<String, i64>,
    hotbar: &mut [ItemSlot],
    storage: &mut [ItemSlot],
) {
    // 原本は hotbar+storage を1列として扱い、ID ごとのキー順に注ぐ。
    let mut ids: Vec<&String> = totals.keys().collect();
    ids.sort();
    let total_len = hotbar.len() + storage.len();
    let get = |hotbar: &[ItemSlot], storage: &[ItemSlot], i: usize| -> ItemSlot {
        if i < hotbar.len() {
            hotbar[i].clone()
        } else {
            storage[i - hotbar.len()].clone()
        }
    };
    let set = |hotbar: &mut [ItemSlot], storage: &mut [ItemSlot], i: usize, v: ItemSlot| {
        if i < hotbar.len() {
            hotbar[i] = v;
        } else {
            storage[i - hotbar.len()] = v;
        }
    };
    for id in ids {
        let mut remaining = totals[id] - (slot_total(hotbar, id) + slot_total(storage, id));
        for i in 0..total_len {
            if remaining <= 0 {
                break;
            }
            if let Some(mut slot) = get(hotbar, storage, i) {
                if slot.id == *id && slot.count < STACK_MAX {
                    let add = (STACK_MAX - slot.count).min(remaining);
                    slot.count += add;
                    remaining -= add;
                    set(hotbar, storage, i, Some(slot));
                }
            }
        }
        for i in 0..total_len {
            if remaining <= 0 {
                break;
            }
            if get(hotbar, storage, i).is_none() {
                let put = STACK_MAX.min(remaining);
                set(
                    hotbar,
                    storage,
                    i,
                    Some(ItemSlotData {
                        id: id.clone(),
                        count: put,
                    }),
                );
                remaining -= put;
            }
        }
    }
}

pub struct InvView {
    pub hotbar: Vec<ItemSlot>,
    pub storage: Vec<ItemSlot>,
    pub items: HashMap<String, i64>,
}

/// どんな形のプロフィールからでもインベントリを取り出す（読み取り用）。
/// 枠が無い旧形式は集計から注いだ状態として扱う。
fn inv_of(profile: &PlayerProfile) -> InvView {
    let mut items = profile.items.clone();
    // parseItems 相当: 定義が無い ID と 0 以下を落とす。
    items.retain(|id, n| item_by_id(id).is_some() && *n > 0);
    let mut hotbar = parse_slots(Some(&slots_to_value(&profile.hotbar)), HOTBAR_SLOTS);
    let mut storage = parse_slots(Some(&slots_to_value(&profile.storage)), STORAGE_SLOTS);
    if hotbar.is_none() || storage.is_none() {
        let mut hb = empty_slots(HOTBAR_SLOTS);
        let mut st = empty_slots(STORAGE_SLOTS);
        pour_into_slots(&items, &mut hb, &mut st);
        hotbar = Some(hb);
        storage = Some(st);
    }
    let hotbar = hotbar.unwrap();
    let storage = storage.unwrap();
    // 枠にあるのに集計に無い分は失わない（集計を枠に合わせて底上げする）。
    for slot in hotbar.iter().chain(storage.iter()).flatten() {
        let slotted = slot_total(&hotbar, &slot.id) + slot_total(&storage, &slot.id);
        let cur = items.get(&slot.id).copied().unwrap_or(0);
        if cur < slotted {
            items.insert(slot.id.clone(), slotted);
        }
    }
    InvView {
        hotbar,
        storage,
        items,
    }
}

fn slots_to_value(slots: &[ItemSlot]) -> Value {
    Value::Array(
        slots
            .iter()
            .map(|s| match s {
                Some(d) => json!({ "id": d.id, "count": d.count }),
                None => Value::Null,
            })
            .collect(),
    )
}

/// 壊れたデータは既定値に落とす（範囲外はクランプ）。文字列でもオブジェクトでも受ける。
pub fn parse_profile(raw: &Value) -> PlayerProfile {
    let data: Option<Map<String, Value>> = match raw {
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.as_object().cloned()),
        Value::Object(o) => Some(o.clone()),
        _ => None,
    };
    let Some(data) = data else {
        return default_profile();
    };
    let get = |k: &str| data.get(k);
    // インベントリは items/hotbar/storage だけから復元する。
    let mut probe = default_profile();
    probe.items = parse_items(get("items"));
    probe.hotbar = match parse_slots(get("hotbar"), HOTBAR_SLOTS) {
        Some(s) => s,
        None => empty_slots(HOTBAR_SLOTS),
    };
    probe.storage = match parse_slots(get("storage"), STORAGE_SLOTS) {
        Some(s) => s,
        None => empty_slots(STORAGE_SLOTS),
    };
    // 枠が配列でなかった場合は旧形式として集計から注ぐ。
    let inv = if get("hotbar").map(|v| v.is_array()).unwrap_or(false)
        && get("storage").map(|v| v.is_array()).unwrap_or(false)
    {
        inv_of(&probe)
    } else {
        let mut hb = empty_slots(HOTBAR_SLOTS);
        let mut st = empty_slots(STORAGE_SLOTS);
        let items = probe.items.clone();
        pour_into_slots(&items, &mut hb, &mut st);
        // 枠にあるのに集計に無い分の底上げは不要（枠は集計から作った）。
        InvView {
            hotbar: hb,
            storage: st,
            items,
        }
    };
    let role_raw = get("role").and_then(|v| v.as_str()).unwrap_or("");
    let role = if is_adventure_role_id(role_raw) {
        role_raw.to_string()
    } else {
        "free".to_string()
    };
    let home_warp_at = clamp_int(get("homeWarpAt"), 0, i64::MAX, 0);
    let stats = parse_stats(get("stats"));
    let title = parse_title(get("title"));
    let token_count = clamp_int(get("tokenConvertCount"), 0, 100_000, 0);
    PlayerProfile {
        coins: clamp_int(get("coins"), 0, i64::MAX, STARTING_COINS),
        hunger: clamp_vital(get("hunger"), 0.0, HUNGER_MAX as f64, HUNGER_MAX as f64),
        hp: clamp_vital(get("hp"), 0.0, (HP_MAX + 20) as f64, HP_MAX as f64),
        status: parse_status(get("status")),
        vital_at: clamp_int(get("vitalAt"), 0, i64::MAX, 0),
        vital_x: parse_vital_coord(get("vitalX")),
        vital_y: parse_vital_coord(get("vitalY")),
        vital_space: parse_vital_space(get("vitalSpace")),
        respawn: parse_point(get("respawn")),
        rest_point: parse_point(get("restPoint")),
        last_damage_at: clamp_int(get("lastDamageAt"), 0, i64::MAX, 0),
        deaths: clamp_int(get("deaths"), 0, i64::MAX, 0),
        items: inv.items,
        hotbar: inv.hotbar,
        storage: inv.storage,
        steal_actor_at: clamp_int(get("stealActorAt"), 0, i64::MAX, 0),
        steal_target_at: clamp_int(get("stealTargetAt"), 0, i64::MAX, 0),
        token_convert_nonce: get("tokenConvertNonce")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        token_convert_count: if token_count != 0 {
            Some(token_count)
        } else {
            None
        },
        role_picked: get("rolePicked").and_then(|v| v.as_bool()) == Some(true) || role != "free",
        role,
        mastery: parse_mastery(get("mastery")),
        skill_at: parse_skill_at(get("skillAt")),
        taunt_until: clamp_int(get("tauntUntil"), 0, i64::MAX, 0),
        revive_mark: parse_revive_mark(get("reviveMark")),
        pending_teleport: parse_pending_teleport(get("pendingTeleport")),
        last_death: parse_last_death(get("lastDeath")),
        tent_tier: clamp_int(get("tentTier"), 0, 2, 0),
        enhance: parse_enhance(get("enhance")),
        tool_hp: parse_tool_hp(get("toolHp")),
        discovered_recipes: parse_discovered_recipes(get("discoveredRecipes")),
        spawn_protected_until: clamp_int(get("spawnProtectedUntil"), 0, i64::MAX, 0),
        home_warp_at: if home_warp_at > 0 {
            Some(home_warp_at)
        } else {
            None
        },
        stats,
        title,
    }
}

fn parse_mastery(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if !is_adventure_role_id(k) {
                continue;
            }
            if let Some(xp) = v.get("xp").and_then(as_f64) {
                if xp > 0.0 {
                    out.insert(k.clone(), xp.floor() as i64);
                }
            }
        }
    }
    out
}

fn parse_skill_at(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(n) = as_f64(v) {
                if n > 0.0 {
                    out.insert(k.clone(), n.floor() as i64);
                }
            }
        }
    }
    out
}

fn parse_revive_mark(raw: Option<&Value>) -> Option<(String, i64)> {
    let obj = raw.and_then(|v| v.as_object())?;
    let space = obj.get("space").and_then(|v| v.as_str())?;
    let at = obj.get("at").and_then(as_f64)?;
    Some((space.chars().take(64).collect(), at.floor() as i64))
}

fn parse_pending_teleport(raw: Option<&Value>) -> Option<(String, f64, f64)> {
    let obj = raw.and_then(|v| v.as_object())?;
    let space = obj.get("space").and_then(|v| v.as_str())?;
    let x = obj.get("x").and_then(as_f64)?;
    let y = obj.get("y").and_then(as_f64)?;
    Some((space.chars().take(64).collect(), x, y))
}

/// PvP 死亡通知を読む（落とした物は定義のあるアイテムだけ残す）。
fn parse_last_death(raw: Option<&Value>) -> Option<LastDeath> {
    let obj = raw.and_then(|v| v.as_object())?;
    let at = obj.get("at").and_then(as_f64)?;
    if at <= 0.0 {
        return None;
    }
    let mut dropped = HashMap::new();
    if let Some(d) = obj.get("dropped").and_then(|v| v.as_object()) {
        for (id, count) in d {
            if item_by_id(id).is_none() {
                continue;
            }
            let n = clamp_int(Some(count), 0, 9999, 0);
            if n > 0 {
                dropped.insert(id.clone(), n);
            }
        }
    }
    Some(LastDeath {
        at: at.floor() as i64,
        dropped,
    })
}

/// 行動統計のキー（これ以外は復元しない）。
pub const PROFILE_STAT_KEYS: &[&str] = &[
    "chops",
    "mines",
    "harvests",
    "places",
    "fortifies",
    "crafts",
    "smelts",
    "cooks",
    "weaves",
    "enhances",
    "kills",
    "bossKills",
    "dungeons",
    "trades",
    "fishes",
];

/// 行動統計の復元（正の整数のみ・上限あり）。
pub fn parse_stats(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if !PROFILE_STAT_KEYS.contains(&k.as_str()) {
                continue;
            }
            if let Some(n) = as_f64(v) {
                if n > 0.0 {
                    out.insert(k.clone(), (n.floor() as i64).min(1_000_000_000));
                }
            }
        }
    }
    out
}

pub fn parse_title(raw: Option<&Value>) -> Option<String> {
    let s = raw.and_then(|v| v.as_str())?;
    let cleaned: String = s
        .chars()
        .map(|c| {
            if (c as u32) < 0x20 || (c as u32) == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed: String = cleaned.trim().chars().take(12).collect();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// 行動統計のカウンタを加算した新しいプロフィールを返す（純粋関数）。
pub fn bump_profile_stat(profile: &PlayerProfile, key: &str, by: i64) -> PlayerProfile {
    let mut next = profile.clone();
    if !PROFILE_STAT_KEYS.contains(&key) || by <= 0 {
        return next;
    }
    let cur = next.stats.get(key).copied().unwrap_or(0);
    next.stats
        .insert(key.to_string(), (cur + by).min(1_000_000_000));
    next
}

/// 発見済みレシピの復元（文字列だけ通し、重複を除いて上限で切る）。
pub fn parse_discovered_recipes(raw: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                if s.is_empty() || out.iter().any(|x| x == s) {
                    continue;
                }
                out.push(s.to_string());
                if out.len() >= 500 {
                    break;
                }
            }
        }
    }
    out
}

/// 強化レベルの復元（範囲外は落とす）。
pub fn parse_enhance(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, level) in obj {
            if let Some(n) = as_f64(level) {
                let lv = n.floor() as i64;
                if lv > 0 {
                    out.insert(id.clone(), lv.min(ENHANCE_MAX_LEVEL));
                }
            }
        }
    }
    out
}

/// 道具の残り耐久の復元（道具以外・満タン以上・0以下は落とす＝満タン扱い）。
pub fn parse_tool_hp(raw: Option<&Value>) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some(obj) = raw.and_then(|v| v.as_object()) {
        for (id, hp) in obj {
            let Some(def) = item_by_id(id) else { continue };
            let (Some(_), Some(dur)) = (def.tool, def.durability) else {
                continue;
            };
            if let Some(n) = as_f64(hp) {
                let v = n.floor() as i64;
                if v > 0 && v < dur {
                    out.insert(id.clone(), v);
                }
            }
        }
    }
    out
}

/// 道具強化の最大レベル。
pub const ENHANCE_MAX_LEVEL: i64 = 3;
/// 強化1回のコイン価格（レベル+1 ごとにこの額 × (現在レベル+1)）。
pub const ENHANCE_BASE_COST: i64 = 150;
/// 強化に要る素材（道具の tier ごと）。
pub fn enhance_material(tier: i64) -> Option<(&'static str, i64)> {
    Some(match tier {
        1 => ("wood", 2),
        2 => ("stone", 2),
        3 => ("iron_ingot", 1),
        4 => ("mithril", 1),
        _ => return None,
    })
}

fn parse_status(raw: Option<&Value>) -> Vec<StatusEffect> {
    let mut out = Vec::new();
    if let Some(arr) = raw.and_then(|v| v.as_array()) {
        for v in arr {
            let Some(obj) = v.as_object() else { continue };
            let Some(kind) = obj
                .get("kind")
                .and_then(|k| k.as_str())
                .and_then(StatusKind::from_str)
            else {
                continue;
            };
            if let Some(until) = obj.get("until").and_then(as_f64) {
                if until > 0.0 {
                    out.push(StatusEffect {
                        kind,
                        until: until.floor() as i64,
                    });
                }
            }
        }
    }
    out.truncate(4);
    out
}

/// 前回精算位置の座標を読む（範囲外・非数は None）。
fn parse_vital_coord(v: Option<&Value>) -> Option<f64> {
    v.and_then(as_f64)
        .map(|n| n.clamp(-1_000_000.0, 1_000_000.0))
}

/// 前回精算位置の空間を読む（空文字・非文字列は None）。
fn parse_vital_space(v: Option<&Value>) -> Option<String> {
    let s = v.and_then(|x| x.as_str())?;
    if s.is_empty() {
        return None;
    }
    Some(s.chars().take(64).collect())
}

fn parse_point(raw: Option<&Value>) -> Option<RespawnPoint> {
    let obj = raw.and_then(|v| v.as_object())?;
    let x = obj.get("x").and_then(as_f64)?;
    let y = obj.get("y").and_then(as_f64)?;
    Some(RespawnPoint {
        x: x.clamp(-1_000_000.0, 1_000_000.0),
        y: y.clamp(-1_000_000.0, 1_000_000.0),
    })
}

fn slot_json(slot: &ItemSlot) -> Value {
    match slot {
        Some(d) => json!({ "id": d.id, "count": d.count }),
        None => Value::Null,
    }
}

fn point_json(p: &Option<RespawnPoint>) -> Value {
    match p {
        Some(pt) => json!({ "x": pt.x, "y": pt.y }),
        None => Value::Null,
    }
}

fn map_i64_json(m: &HashMap<String, i64>) -> Value {
    let mut obj = Map::new();
    let mut keys: Vec<&String> = m.keys().collect();
    keys.sort();
    for k in keys {
        obj.insert(k.clone(), json!(m[k]));
    }
    Value::Object(obj)
}

pub fn serialize_profile(profile: &PlayerProfile) -> String {
    let inv = inv_of(profile);
    let stats = profile.stats.clone();
    let mut out = Map::new();
    out.insert(
        "coins".into(),
        json!(clamp_int(Some(&json!(profile.coins)), 0, i64::MAX, 0)),
    );
    out.insert(
        "hunger".into(),
        json!(clamp_vital(
            Some(&json!(profile.hunger)),
            0.0,
            HUNGER_MAX as f64,
            0.0
        )),
    );
    out.insert(
        "hp".into(),
        json!(clamp_vital(
            Some(&json!(profile.hp)),
            0.0,
            (HP_MAX + 20) as f64,
            HP_MAX as f64
        )),
    );
    out.insert(
        "status".into(),
        Value::Array(
            parse_status(Some(&Value::Array(
                profile
                    .status
                    .iter()
                    .map(|e| json!({ "kind": e.kind.as_str(), "until": e.until }))
                    .collect(),
            )))
            .iter()
            .map(|e| json!({ "kind": e.kind.as_str(), "until": e.until }))
            .collect(),
        ),
    );
    out.insert("vitalAt".into(), json!(profile.vital_at.max(0)));
    // 前回精算位置は3点そろったときだけ書く（欠けた状態を保存しない）
    if let (Some(x), Some(y), Some(space)) =
        (profile.vital_x, profile.vital_y, &profile.vital_space)
    {
        out.insert("vitalX".into(), json!(x.clamp(-1_000_000.0, 1_000_000.0)));
        out.insert("vitalY".into(), json!(y.clamp(-1_000_000.0, 1_000_000.0)));
        out.insert(
            "vitalSpace".into(),
            json!(space.chars().take(64).collect::<String>()),
        );
    }
    out.insert("respawn".into(), point_json(&profile.respawn));
    out.insert("restPoint".into(), point_json(&profile.rest_point));
    out.insert("lastDamageAt".into(), json!(profile.last_damage_at.max(0)));
    out.insert("deaths".into(), json!(profile.deaths.max(0)));
    out.insert("items".into(), map_i64_json(&inv.items));
    out.insert(
        "hotbar".into(),
        Value::Array(inv.hotbar.iter().map(slot_json).collect()),
    );
    out.insert(
        "storage".into(),
        Value::Array(inv.storage.iter().map(slot_json).collect()),
    );
    out.insert("stealActorAt".into(), json!(profile.steal_actor_at.max(0)));
    out.insert(
        "stealTargetAt".into(),
        json!(profile.steal_target_at.max(0)),
    );
    if let Some(nonce) = &profile.token_convert_nonce {
        out.insert("tokenConvertNonce".into(), json!(nonce));
    }
    if let Some(n) = profile.token_convert_count {
        if n != 0 {
            out.insert("tokenConvertCount".into(), json!(n.clamp(0, 100_000)));
        }
    }
    out.insert(
        "role".into(),
        json!(if is_adventure_role_id(&profile.role) {
            profile.role.as_str()
        } else {
            "free"
        }),
    );
    out.insert(
        "rolePicked".into(),
        json!(
            profile.role_picked || (is_adventure_role_id(&profile.role) && profile.role != "free")
        ),
    );
    out.insert(
        "mastery".into(),
        Value::Object({
            let mut m = Map::new();
            let mut keys: Vec<&String> = profile.mastery.keys().collect();
            keys.sort();
            for k in keys {
                m.insert(k.clone(), json!({ "xp": profile.mastery[k] }));
            }
            m
        }),
    );
    out.insert("skillAt".into(), map_i64_json(&profile.skill_at));
    out.insert("tauntUntil".into(), json!(profile.taunt_until.max(0)));
    out.insert(
        "reviveMark".into(),
        match &profile.revive_mark {
            Some((space, at)) => json!({ "space": space, "at": at }),
            None => Value::Null,
        },
    );
    out.insert(
        "pendingTeleport".into(),
        match &profile.pending_teleport {
            Some((space, x, y)) => json!({ "space": space, "x": x, "y": y }),
            None => Value::Null,
        },
    );
    out.insert(
        "lastDeath".into(),
        match &profile.last_death {
            Some(d) => json!({ "at": d.at, "dropped": map_i64_json(&d.dropped) }),
            None => Value::Null,
        },
    );
    out.insert("tentTier".into(), json!(profile.tent_tier.clamp(0, 2)));
    out.insert("enhance".into(), map_i64_json(&profile.enhance));
    out.insert("toolHp".into(), map_i64_json(&profile.tool_hp));
    out.insert(
        "discoveredRecipes".into(),
        Value::Array(
            profile
                .discovered_recipes
                .iter()
                .map(|s| json!(s))
                .collect(),
        ),
    );
    out.insert(
        "spawnProtectedUntil".into(),
        json!(profile.spawn_protected_until.max(0)),
    );
    if let Some(at) = profile.home_warp_at {
        if at > 0 {
            out.insert("homeWarpAt".into(), json!(at));
        }
    }
    if !stats.is_empty() {
        out.insert("stats".into(), map_i64_json(&stats));
    }
    if let Some(title) = &profile.title {
        if let Some(t) = parse_title(Some(&json!(title))) {
            out.insert("title".into(), json!(t));
        }
    }
    Value::Object(out).to_string()
}

// ---------------------------------------------------------------- インベントリ
/// 総所持数（ホットバー＋ストレージ＋あふれ分）。
pub fn count_item(profile: &PlayerProfile, item_id: &str) -> i64 {
    let inv = inv_of(profile);
    let slotted = slot_total(&inv.hotbar, item_id) + slot_total(&inv.storage, item_id);
    inv.items.get(item_id).copied().unwrap_or(0).max(slotted)
}

/// あふれ分（枠に入っていない数）。
pub fn overflow_count(profile: &PlayerProfile, item_id: &str) -> i64 {
    let inv = inv_of(profile);
    let slotted = slot_total(&inv.hotbar, item_id) + slot_total(&inv.storage, item_id);
    (inv.items.get(item_id).copied().unwrap_or(0) - slotted).max(0)
}

fn with_inv(profile: &PlayerProfile, inv: InvView) -> PlayerProfile {
    let mut next = profile.clone();
    next.items = inv.items;
    next.hotbar = inv.hotbar;
    next.storage = inv.storage;
    next
}

/// アイテムを加える。注ぐ順は「ホットバーの既存スタック →
/// ストレージの既存スタック → ホットバーの空き枠 → ストレージの
/// 空き枠」で、入りきらない分はあふれ分になる（総数は必ず増える）。
/// 負数を渡すとその分だけ減らす（0未満にはならない）。
pub fn add_item(profile: &PlayerProfile, item_id: &str, count: i64) -> PlayerProfile {
    if count < 0 {
        if let Some(removed) = remove_item(profile, item_id, -count) {
            return removed;
        }
        // 足りない分はあるだけ減らす（旧 addItem の負数挙動）
        let inv = inv_of(profile);
        let total = count_item(profile, item_id);
        let hotbar: Vec<ItemSlot> = inv
            .hotbar
            .iter()
            .map(|s| match s {
                Some(d) if d.id == item_id => None,
                other => other.clone(),
            })
            .collect();
        let storage: Vec<ItemSlot> = inv
            .storage
            .iter()
            .map(|s| match s {
                Some(d) if d.id == item_id => None,
                other => other.clone(),
            })
            .collect();
        let mut items = inv.items.clone();
        if total + count > 0 {
            items.insert(item_id.to_string(), total + count);
        } else {
            items.remove(item_id);
        }
        return with_inv(
            profile,
            InvView {
                hotbar,
                storage,
                items,
            },
        );
    }
    if count == 0 || item_by_id(item_id).is_none() {
        return profile.clone();
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if let Some(d) = slot {
                if d.id == item_id && d.count < STACK_MAX {
                    let add = (STACK_MAX - d.count).min(remaining);
                    d.count += add;
                    remaining -= add;
                }
            }
        }
    }
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            if slot.is_none() {
                let put = STACK_MAX.min(remaining);
                *slot = Some(ItemSlotData {
                    id: item_id.to_string(),
                    count: put,
                });
                remaining -= put;
            }
        }
    }
    let mut items = inv.items.clone();
    items.insert(item_id.to_string(), count_item(profile, item_id) + count);
    with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items,
        },
    )
}

/// アイテムを減らす。引き出し順は「ホットバーのスタック →
/// ストレージのスタック → あふれ分」。足りなければ None（何も変えない）。
pub fn remove_item(profile: &PlayerProfile, item_id: &str, count: i64) -> Option<PlayerProfile> {
    if count <= 0 {
        return Some(profile.clone());
    }
    if count_item(profile, item_id) < count {
        return None;
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let mut remaining = count;
    for slots in [&mut hotbar, &mut storage] {
        for slot in slots.iter_mut() {
            if remaining <= 0 {
                break;
            }
            let take = match slot {
                Some(d) if d.id == item_id => d.count.min(remaining),
                _ => 0,
            };
            if take > 0 {
                if let Some(d) = slot {
                    d.count -= take;
                    remaining -= take;
                    if d.count <= 0 {
                        *slot = None;
                    }
                }
            }
        }
    }
    // remaining はあふれ分から引かれる（集計だけを減らせばよい）
    let mut items = inv.items.clone();
    let next = count_item(profile, item_id) - count;
    if next > 0 {
        items.insert(item_id.to_string(), next);
    } else {
        items.remove(item_id);
    }
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items,
        },
    ))
}

// ---------------------------------------------------------------- 道具の耐久
/// その種類で実際に使われる道具（実効ティア = ティア + 強化 が最大の1本）。
pub fn best_tool_item(profile: &PlayerProfile, kind: ToolKind) -> Option<&'static ItemDef> {
    let mut best: Option<&ItemDef> = None;
    let mut best_eff = -1i64;
    for def in ITEMS.iter() {
        if def.tool != Some(kind) || count_item(profile, def.id) <= 0 {
            continue;
        }
        let eff = def.tier.unwrap_or(0) + profile.enhance.get(def.id).copied().unwrap_or(0);
        let better = eff > best_eff
            || (eff == best_eff
                && best
                    .map(|b| {
                        def.tier.unwrap_or(0) > b.tier.unwrap_or(0)
                            || (def.tier.unwrap_or(0) == b.tier.unwrap_or(0)
                                && def.durability.unwrap_or(0) > b.durability.unwrap_or(0))
                    })
                    .unwrap_or(false));
        if better {
            best = Some(def);
            best_eff = eff;
        }
    }
    best
}

/// 使用中の1本の残り耐久（満タンは上限そのもの。持っていなければ 0）。
pub fn tool_hp_of(profile: &PlayerProfile, item_id: &str) -> i64 {
    let Some(def) = item_by_id(item_id) else {
        return 0;
    };
    let (Some(_), Some(dur)) = (def.tool, def.durability) else {
        return 0;
    };
    if count_item(profile, item_id) <= 0 {
        return 0;
    }
    profile.tool_hp.get(item_id).copied().unwrap_or(dur)
}

/// 残り耐久の割合（1 = 無傷）。道具でない・持っていない場合は None。
pub fn tool_durability_fraction(profile: &PlayerProfile, item_id: &str) -> Option<f64> {
    let def = item_by_id(item_id)?;
    let (Some(_), Some(dur)) = (def.tool, def.durability) else {
        return None;
    };
    if count_item(profile, item_id) <= 0 {
        return None;
    }
    Some(tool_hp_of(profile, item_id) as f64 / dur as f64)
}

pub struct WearResult {
    pub profile: PlayerProfile,
    /// この使用で壊れた道具のアイテム ID（壊れなければ None）。
    pub broke_item_id: Option<String>,
}

/// 道具を amount 回ぶん使う（耐久を削る）。尽きたらその種類の最良の1本が
/// 壊れて所持から消え、残量記録も消える（次に使う1本は満タン）。
pub fn wear_tool(profile: &PlayerProfile, kind: ToolKind, amount: i64) -> WearResult {
    let unchanged = || WearResult {
        profile: profile.clone(),
        broke_item_id: None,
    };
    let Some(def) = best_tool_item(profile, kind) else {
        return unchanged();
    };
    let Some(_) = def.durability else {
        return unchanged();
    };
    if amount <= 0 {
        return unchanged();
    }
    let left = tool_hp_of(profile, def.id) - amount;
    if left > 0 {
        let mut next = profile.clone();
        next.tool_hp.insert(def.id.to_string(), left);
        return WearResult {
            profile: next,
            broke_item_id: None,
        };
    }
    let Some(removed) = remove_item(profile, def.id, 1) else {
        return unchanged();
    };
    let mut next = removed;
    next.tool_hp.remove(def.id);
    WearResult {
        profile: next,
        broke_item_id: Some(def.id.to_string()),
    }
}

/// ホットバーとストレージの枠を入れ替える。添字が不正なら None。
pub fn swap_slots(
    profile: &PlayerProfile,
    hotbar_index: i64,
    storage_index: i64,
) -> Option<PlayerProfile> {
    if !(0..HOTBAR_SLOTS as i64).contains(&hotbar_index)
        || !(0..STORAGE_SLOTS as i64).contains(&storage_index)
    {
        return None;
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let hi = hotbar_index as usize;
    let si = storage_index as usize;
    std::mem::swap(&mut hotbar[hi], &mut storage[si]);
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items: inv.items,
        },
    ))
}

/// スロットの住所（インベントリ整理用）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotZone {
    Hotbar,
    Storage,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotRef {
    pub zone: SlotZone,
    pub index: usize,
}

pub fn parse_slot_ref(raw: &Value) -> Option<SlotRef> {
    let obj = raw.as_object()?;
    let zone = match obj.get("zone").and_then(|v| v.as_str())? {
        "hotbar" => SlotZone::Hotbar,
        "storage" => SlotZone::Storage,
        _ => return None,
    };
    let index = obj.get("index").and_then(as_f64)?.floor() as i64;
    let max = match zone {
        SlotZone::Hotbar => HOTBAR_SLOTS,
        SlotZone::Storage => STORAGE_SLOTS,
    } as i64;
    if index < 0 || index >= max {
        return None;
    }
    Some(SlotRef {
        zone,
        index: index as usize,
    })
}

/// 任意スロット間の移動（マイクラ式の整理）: 空き枠へは移動、同種は
/// 合算（上限 STACK_MAX、あふれた分は元の枠に残る）、異種は入れ替え。
/// 住所が不正なら None。総量は常に保存されるため items 集計は不変。
pub fn move_slot(
    profile: &PlayerProfile,
    from_raw: &Value,
    to_raw: &Value,
) -> Option<PlayerProfile> {
    let from = parse_slot_ref(from_raw)?;
    let to = parse_slot_ref(to_raw)?;
    if from == to {
        return Some(profile.clone());
    }
    let inv = inv_of(profile);
    let mut hotbar = inv.hotbar.clone();
    let mut storage = inv.storage.clone();
    let get = |hotbar: &[ItemSlot], storage: &[ItemSlot], r: SlotRef| -> ItemSlot {
        match r.zone {
            SlotZone::Hotbar => hotbar[r.index].clone(),
            SlotZone::Storage => storage[r.index].clone(),
        }
    };
    let src = get(&hotbar, &storage, from)?;
    let dst = get(&hotbar, &storage, to);
    let set =
        |hotbar: &mut Vec<ItemSlot>, storage: &mut Vec<ItemSlot>, r: SlotRef, v: ItemSlot| match r
            .zone
        {
            SlotZone::Hotbar => hotbar[r.index] = v,
            SlotZone::Storage => storage[r.index] = v,
        };
    match dst {
        None => {
            set(&mut hotbar, &mut storage, to, Some(src));
            set(&mut hotbar, &mut storage, from, None);
        }
        Some(d) if d.id == src.id => {
            let moved = (STACK_MAX - d.count).min(src.count);
            if moved <= 0 {
                return Some(profile.clone());
            }
            set(
                &mut hotbar,
                &mut storage,
                to,
                Some(ItemSlotData {
                    id: d.id.clone(),
                    count: d.count + moved,
                }),
            );
            let rest = src.count - moved;
            set(
                &mut hotbar,
                &mut storage,
                from,
                if rest > 0 {
                    Some(ItemSlotData {
                        id: src.id.clone(),
                        count: rest,
                    })
                } else {
                    None
                },
            );
        }
        Some(d) => {
            set(&mut hotbar, &mut storage, to, Some(src));
            set(&mut hotbar, &mut storage, from, Some(d));
        }
    }
    Some(with_inv(
        profile,
        InvView {
            hotbar,
            storage,
            items: inv.items,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_parse() {
        let p = parse_profile(&Value::Null);
        assert_eq!(p.hp, 100.0);
        assert_eq!(p.hunger, 100.0);
        assert_eq!(p.hotbar.len(), HOTBAR_SLOTS);
        assert_eq!(p.storage.len(), STORAGE_SLOTS);
        // 壊れた値はクランプされる。
        let p2 = parse_profile(&json!({ "hp": 9999, "hunger": -5, "role": "guard", "coins": 42 }));
        assert_eq!(p2.hp, 120.0);
        assert_eq!(p2.hunger, 0.0);
        assert_eq!(p2.role, "guard");
        assert!(p2.role_picked); // 旧データで役職ありは選択済み扱い
        assert_eq!(max_hp_for(&p2), 120);
    }

    #[test]
    fn legacy_items_pour_into_slots() {
        // 旧形式（枠なし・集計のみ）は枠へ注がれる。
        let p = parse_profile(&json!({ "items": { "wood": 150, "unknown_item": 5 } }));
        assert_eq!(count_item(&p, "wood"), 150);
        assert_eq!(count_item(&p, "unknown_item"), 0);
        // 注ぐ順はホットバーから: 99 + 51 がホットバーに入る。
        assert_eq!(p.hotbar[0].as_ref().unwrap().count, 99);
        assert_eq!(p.hotbar[1].as_ref().unwrap().count, 51);
        assert_eq!(slot_total(&p.storage, "wood"), 0);
    }

    #[test]
    fn add_remove_roundtrip() {
        let p = default_profile();
        let p = add_item(&p, "stone", 120);
        assert_eq!(count_item(&p, "stone"), 120);
        let p = remove_item(&p, "stone", 30).unwrap();
        assert_eq!(count_item(&p, "stone"), 90);
        assert!(remove_item(&p, "stone", 1000).is_none());
        // 負数の add は減算として働く。
        let p = add_item(&p, "stone", -90);
        assert_eq!(count_item(&p, "stone"), 0);
    }

    #[test]
    fn tool_wear_and_break() {
        let p = add_item(&default_profile(), "wooden_axe", 1);
        let r = wear_tool(&p, ToolKind::Axe, 10);
        assert!(r.broke_item_id.is_none());
        assert_eq!(tool_hp_of(&r.profile, "wooden_axe"), 50);
        let r2 = wear_tool(&r.profile, ToolKind::Axe, 50);
        assert_eq!(r2.broke_item_id.as_deref(), Some("wooden_axe"));
        assert_eq!(count_item(&r2.profile, "wooden_axe"), 0);
    }

    #[test]
    fn serialize_roundtrip() {
        let p = add_item(&default_profile(), "bread", 3);
        let s = serialize_profile(&p);
        let back = parse_profile(&Value::String(s));
        assert_eq!(count_item(&back, "bread"), 3);
        assert_eq!(back.hp, p.hp);
    }

    #[test]
    fn move_and_swap() {
        let p = add_item(&default_profile(), "wood", 10);
        let moved = move_slot(
            &p,
            &json!({ "zone": "hotbar", "index": 0 }),
            &json!({ "zone": "storage", "index": 3 }),
        )
        .unwrap();
        assert_eq!(slot_total(&moved.storage, "wood"), 10);
        assert_eq!(slot_total(&moved.hotbar, "wood"), 0);
        let swapped = swap_slots(&moved, 0, 3).unwrap();
        assert_eq!(slot_total(&swapped.hotbar, "wood"), 10);
        assert!(swap_slots(&p, 99, 0).is_none());
    }
}
