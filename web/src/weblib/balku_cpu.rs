//! BALKU の CPU プレイヤーの方策（サーバー専用）。
//!
//! 原本: deshihito/BOT web/lib/balku/balku-cpu.ts
//! CPU は通常の着席プレイヤーとして扱い、行動は人間と同じ apply_action の
//! 経路で適用する。このモジュールは「合法手の中から次の1手を選ぶ」純粋
//! 関数だけを持ち、状態の保持やタイミング制御は rooms::balku 側
//! （cpuDueAt の予約と進行処理）が担う。
//! 方針は「強さ」より「ゲームが成立し、詰まらず、噛み合う」こと優先:
//! - 揃っている企画は公開で提出する
//! - あと少しで揃う企画は市場で買ってから提出する
//! - 素材が少し足りない企画は低確率で伏せ提出（ブラフ）する
//! - どれも無ければ余剰素材を売ってコインを整え、パスする
//! - 他社の伏せ提出への BALKU は控えめな確率（約15%）でのみコールする
//! - オークションは「自分の企画に必要な素材」が市場価格以下なら入札する
//! - 強制BALKU権など任意行使の権利は使わない（安全側）

use super::balku_game::{
    apply_action, get_market_price, is_targeted_effect, requirement_amount, select_legal_materials,
    GameAction, GameCard, GamePlayer, MaterialCard, MaterialKind, Phase, ProjectCard, Rng,
    RoomGameState,
};

/// CPU の表示名プール（工事テーマ）。空席へこの順で割り当てる。
pub const CPU_NAMES: [&str; 5] = [
    "CPU タクト",
    "CPU ハンマー",
    "CPU スコップ",
    "CPU ドリル",
    "CPU ヘルメット",
];

/// 使われていない最初の CPU 名を返す（全部使われていたら番号付き）。
pub fn next_cpu_name(used_names: &[String]) -> String {
    for name in CPU_NAMES {
        if !used_names.iter().any(|used| used == name) {
            return name.to_string();
        }
    }
    let mut n = 2;
    while used_names
        .iter()
        .any(|used| used == &format!("CPU タクト{}", n))
    {
        n += 1;
    }
    format!("CPU タクト{}", n)
}

fn player_at(state: &RoomGameState, seat: i64) -> Option<&GamePlayer> {
    state.players.iter().find(|p| p.seat == seat)
}

fn alive_opponents(state: &RoomGameState, seat: i64) -> Vec<&GamePlayer> {
    state
        .players
        .iter()
        .filter(|p| p.seat != seat && !p.eliminated)
        .collect()
}

fn owned_count(hand: &[GameCard], kind: MaterialKind) -> i64 {
    hand.iter()
        .filter(|card| card.as_material().is_some_and(|m| m.material == kind))
        .count() as i64
}

/// 対象指定効果（コイン徴収/手札破棄）の狙い先。対象が居なければ None。
fn pick_effect_target(
    state: &RoomGameState,
    actor: &GamePlayer,
    project: &ProjectCard,
) -> Option<i64> {
    let opponents = alive_opponents(state, actor.seat);
    if opponents.is_empty() {
        return None;
    }
    match project.effect.effect_type {
        super::balku_game::EffectType::StealCoins => {
            let mut sorted = opponents.clone();
            sorted.sort_by(|a, b| b.coins.cmp(&a.coins).then(a.seat.cmp(&b.seat)));
            Some(sorted[0].seat)
        }
        super::balku_game::EffectType::Discard => {
            let mut sorted = opponents.clone();
            sorted.sort_by(|a, b| b.hand.len().cmp(&a.hand.len()).then(a.seat.cmp(&b.seat)));
            Some(sorted[0].seat)
        }
        _ => Some(opponents[0].seat),
    }
}

fn submit_action(
    state: &RoomGameState,
    actor: &GamePlayer,
    project: &ProjectCard,
    materials: &[MaterialCard],
    face_up: bool,
) -> Option<GameAction> {
    let material_ids: Vec<String> = materials.iter().map(|card| card.id.clone()).collect();
    if is_targeted_effect(project.effect.effect_type) {
        let target_seat = pick_effect_target(state, actor, project)?;
        return Some(GameAction::Submit {
            project_id: project.id.clone(),
            material_ids,
            face_up,
            target_seat: Some(target_seat),
        });
    }
    Some(GameAction::Submit {
        project_id: project.id.clone(),
        material_ids,
        face_up,
        target_seat: None,
    })
}

/// 企画の不足状況。kinds = 足りない種類数、total = 足りない総枚数、
/// cost = 市場で揃える費用、missing_kinds = 不足種（条件の定義順）。
struct Shortage {
    kinds: i64,
    total: i64,
    cost: i64,
    missing_kinds: Vec<MaterialKind>,
}

fn shortage(actor: &GamePlayer, project: &ProjectCard) -> Shortage {
    let mut result = Shortage {
        kinds: 0,
        total: 0,
        cost: 0,
        missing_kinds: Vec::new(),
    };
    for (kind, need) in &project.requirements {
        let missing = need - owned_count(&actor.hand, *kind);
        if missing > 0 {
            result.kinds += 1;
            result.total += missing;
            result.cost += missing * get_market_price(*kind);
            result.missing_kinds.push(*kind);
        }
    }
    result
}

/// ブラフ用: 必要素材のうち手札にあるぶんだけ（種類ごとに必要数まで）を添付する。
fn partial_materials(actor: &GamePlayer, project: &ProjectCard) -> Vec<MaterialCard> {
    let mut picked = Vec::new();
    for (kind, need) in &project.requirements {
        let take = owned_count(&actor.hand, *kind).min(*need).max(0) as usize;
        let cards: Vec<MaterialCard> = actor
            .hand
            .iter()
            .filter_map(|card| card.as_material())
            .filter(|material| material.material == *kind)
            .take(take)
            .cloned()
            .collect();
        picked.extend(cards);
    }
    picked
}

/// 自分の手番の主行動を1手だけ決める。手番でなければ None。
/// 「1手」はエンジンの1アクション単位（購入1回・売却1回・提出・パス）。
/// サーバー側が繰り返し呼ぶことで「買って→揃えて→提出」が段階的に進む。
pub fn decide_cpu_turn_action(state: &RoomGameState, seat: i64, rng: Rng) -> Option<GameAction> {
    if state.phase != Phase::Active || state.active_seat != seat {
        return None;
    }
    let actor = player_at(state, seat)?;
    if actor.eliminated || actor.action_used {
        return None;
    }
    let projects: Vec<&ProjectCard> = actor
        .hand
        .iter()
        .filter_map(|card| card.as_project())
        .collect();

    // (1) 必要素材が全部揃っている企画があれば、最高点のものを公開で提出
    let mut legal: Vec<(&ProjectCard, Vec<GameCard>)> = projects
        .iter()
        .filter_map(|project| {
            select_legal_materials(project, &actor.hand).map(|materials| (*project, materials))
        })
        .collect();
    legal.sort_by_key(|entry| std::cmp::Reverse(entry.0.points));
    for (project, materials) in &legal {
        let material_cards: Vec<MaterialCard> = materials
            .iter()
            .filter_map(|card| card.as_material().cloned())
            .collect();
        if let Some(action) = submit_action(state, actor, project, &material_cards, true) {
            return Some(action);
        }
    }

    // (2) 市場で買えば揃う企画があり、コインで賄えるなら不足素材を1枚買う
    let mut buyable: Vec<(&ProjectCard, Shortage)> = projects
        .iter()
        .map(|project| (*project, shortage(actor, project)))
        .filter(|(_, short)| short.kinds > 0 && short.cost <= actor.coins)
        .collect();
    buyable.sort_by(|a, b| a.1.cost.cmp(&b.1.cost).then(b.0.points.cmp(&a.0.points)));
    if let Some((_, short)) = buyable.first() {
        return Some(GameAction::BuyMaterial {
            material: short.missing_kinds[0],
        });
    }

    // (3) 少し足りない企画を低確率で伏せ提出（ブラフ）。不足1種≈30%、2種以上≈10%
    let mut bluffs: Vec<(&ProjectCard, Shortage)> = projects
        .iter()
        .map(|project| (*project, shortage(actor, project)))
        .filter(|(_, short)| short.kinds > 0)
        .collect();
    bluffs.sort_by(|a, b| {
        a.1.kinds
            .cmp(&b.1.kinds)
            .then(a.1.total.cmp(&b.1.total))
            .then(b.0.points.cmp(&a.0.points))
    });
    if let Some((project, short)) = bluffs.first() {
        let probability = if short.kinds == 1 { 0.3 } else { 0.1 };
        if rng() < probability {
            let materials = partial_materials(actor, project);
            if let Some(action) = submit_action(state, actor, project, &materials, false) {
                return Some(action);
            }
        }
    }

    // (4) 余剰素材（どの企画の必要数にも入っていないぶん）を売ってコインを整える
    let mut required_by_kind: Vec<(MaterialKind, i64)> = Vec::new();
    for project in &projects {
        for (kind, need) in &project.requirements {
            if let Some(entry) = required_by_kind.iter_mut().find(|(k, _)| k == kind) {
                entry.1 += need;
            } else {
                required_by_kind.push((*kind, *need));
            }
        }
    }
    let mut surplus_ids: Vec<String> = Vec::new();
    let mut counted: Vec<(MaterialKind, i64)> = Vec::new();
    for card in &actor.hand {
        let Some(material) = card.as_material() else {
            continue;
        };
        let seen = {
            if let Some(entry) = counted.iter_mut().find(|(k, _)| *k == material.material) {
                entry.1 += 1;
                entry.1
            } else {
                counted.push((material.material, 1));
                1
            }
        };
        // 企画が無いときはゴミだけを売る（将来の企画用に素材は残す）
        let keep = if projects.is_empty() {
            if material.material == MaterialKind::Garbage {
                0
            } else {
                i64::MAX
            }
        } else {
            requirement_amount(&required_by_kind, material.material)
        };
        if seen > keep {
            surplus_ids.push(card.id().to_string());
        }
    }
    if !surplus_ids.is_empty() {
        return Some(GameAction::SellCards {
            card_ids: surplus_ids,
        });
    }

    // (5) することが無ければパス
    Some(GameAction::EndTurn)
}

/// オークションへの入札判断。入札するなら金額は最少（現在額+1）。
pub fn decide_cpu_bid(state: &RoomGameState, seat: i64) -> Option<GameAction> {
    if state.phase != Phase::Active {
        return None;
    }
    let auction = state.auction.as_ref()?;
    let actor = player_at(state, seat)?;
    if actor.eliminated {
        return None;
    }
    if auction.highest_bidder_seat == Some(seat) {
        return None;
    }
    let kind = auction.card.as_material()?.material;
    // 自分の手札の企画に必要な素材で、手持ちが不足しているときだけ欲しい
    let needs = actor.hand.iter().any(|card| {
        card.as_project().is_some_and(|project| {
            requirement_amount(&project.requirements, kind) > owned_count(&actor.hand, kind)
        })
    });
    if !needs {
        return None;
    }
    let amount = auction.highest_bid + 1;
    if amount > actor.coins {
        return None;
    }
    if amount > get_market_price(kind) {
        return None;
    }
    Some(GameAction::Bid { amount })
}

/// 他社の伏せ提出（BALKU コール対象）を探す。新しい提出を優先する。
pub fn find_bulk_call_target(state: &RoomGameState, seat: i64) -> Option<(i64, String)> {
    if state.phase != Phase::Active {
        return None;
    }
    let actor = player_at(state, seat)?;
    if actor.eliminated {
        return None;
    }
    for owner in &state.players {
        if owner.seat == seat || owner.eliminated {
            continue;
        }
        for submission in owner.submitted.iter().rev() {
            if !submission.face_up {
                return Some((owner.seat, submission.id.clone()));
            }
        }
    }
    None
}

/// CPU が「次に動くべき理由」を持っているか（タイミング予約の判定用、乱数なし）。
pub fn cpu_action_pending(state: &RoomGameState, cpu_seats: &[i64]) -> bool {
    if state.phase != Phase::Active || cpu_seats.is_empty() {
        return false;
    }
    for seat in cpu_seats {
        if decide_cpu_bid(state, *seat).is_some() {
            return true;
        }
        if find_bulk_call_target(state, *seat).is_some() {
            return true;
        }
    }
    if cpu_seats.contains(&state.active_seat) {
        if let Some(actor) = player_at(state, state.active_seat) {
            if !actor.eliminated {
                return true;
            }
        }
    }
    false
}

/// CPU 全体で次の1手を決める。優先順位: オークション入札 → BALKU
/// コール（約15%）→ 手番 CPU の主行動。何も無ければ None。
pub fn decide_cpu_step(
    state: &RoomGameState,
    cpu_seats: &[i64],
    rng: Rng,
) -> Option<(i64, GameAction)> {
    if state.phase != Phase::Active || cpu_seats.is_empty() {
        return None;
    }
    let mut seats: Vec<i64> = cpu_seats.to_vec();
    seats.sort_unstable();
    for seat in &seats {
        if let Some(bid) = decide_cpu_bid(state, *seat) {
            return Some((*seat, bid));
        }
    }
    for seat in &seats {
        if let Some((target_seat, submission_id)) = find_bulk_call_target(state, *seat) {
            if rng() < 0.15 {
                return Some((
                    *seat,
                    GameAction::BulkCall {
                        target_seat,
                        submission_id,
                    },
                ));
            }
            break; // コール判断の抽選は1回だけ（外れたら主行動へ）
        }
    }
    if cpu_seats.contains(&state.active_seat) {
        let seat = state.active_seat;
        if let Some(action) = decide_cpu_turn_action(state, seat, rng) {
            return Some((seat, action));
        }
    }
    None
}

/// 1手をエンジンへ適用した新しい状態を返す。適用できなければ None。
/// `now` は原本の Date.now() に当たる注入時刻。
pub fn apply_cpu_step_to_state(
    state: &RoomGameState,
    cpu_seats: &[i64],
    now: i64,
    rng: Rng,
) -> Option<RoomGameState> {
    let (seat, action) = decide_cpu_step(state, cpu_seats, rng)?;
    apply_action(state, seat, &action, now, rng).ok()
}

#[cfg(test)]
mod tests {
    use super::super::balku_game::create_lobby_state;
    use super::*;

    #[test]
    fn next_cpu_name_picks_first_unused() {
        assert_eq!(next_cpu_name(&[]), "CPU タクト");
        assert_eq!(
            next_cpu_name(&["CPU タクト".to_string(), "CPU ハンマー".to_string()]),
            "CPU スコップ"
        );
        let all: Vec<String> = CPU_NAMES.iter().map(|s| s.to_string()).collect();
        assert_eq!(next_cpu_name(&all), "CPU タクト2");
    }

    #[test]
    fn no_pending_in_lobby() {
        let state = create_lobby_state("host");
        assert!(!cpu_action_pending(&state, &[0]));
        let mut rng = || 0.0f64;
        assert!(decide_cpu_step(&state, &[0], &mut rng).is_none());
    }
}
