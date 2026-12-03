//! AGO WORLD BOX の経済ブリッジ（Bot 側ワーカー）の純粋関数部。
//! 元: core/general/circulation/worldbox_economy.py
//!
//! Web が bot_kv の名前空間 `worldbox_economy` に積んだ経済オプを、
//! 既存の経済機構で適用するワーカーのうち、IO を伴わない部分:
//! オプの解釈（parse_op）、適用候補の選別（select_pending）、
//! 適用台帳の解釈（parse_applied）、日次経済集計（apply_metric）、
//! 適応ポーリング間隔（next_poll_delay）、gamble の金額計算
//! （gamble_settlement）。
//!
//! 対象外: kv・wallet・原資ストアへの非同期適用そのもの
//! （WorldBoxEconomyWorker の poll_once / _apply_* は配線層の責務。
//! ただし gamble の「払う総額と還流する損失額」の計算は
//! gamble_settlement として切り出した）。
//!
//! Python 版との差分:
//! - 日次集計の dict は BTreeMap で持ち、JSON 化したときのキー順は
//!   挿入順ではなくソート順になる（値の意味は同一）。
//! - parse_op の status は文字列だけを保持する（Python 版は任意の値を
//!   そのまま持つが、比較は "pending" との一致しか行われない）。

use super::{map_to_json, obj_set, parse_json_str, Json};
use std::collections::BTreeMap;

/// 経済オプの保存先名前空間。
pub const NAMESPACE: &str = "worldbox_economy";
/// 計測（日次経済集計）の保存先名前空間。
pub const METRICS_NAMESPACE: &str = "worldbox_metrics_econ";
/// 適用台帳の保存先名前空間。
pub const APPLIED_NAMESPACE: &str = "worldbox_economy_applied";

/// 送受金の相手方として履歴に残すシステムID。
pub const WORLDBOX_ID: &str = "WORLD_BOX";

/// earn の理由ホワイトリスト（Web 側 economy-bridge.ts の EARN_REASONS と同じ集合）。
pub const EARN_REASONS: [&str; 16] = [
    "arena_prize",
    "arena_pvp_fee_refund",
    "arena_pvp_prize",
    "arena_tournament_prize",
    "arena_tournament_refund",
    "casino_tournament_prize",
    "casino_tournament_refund",
    "dungeon_clear",
    "guild_request_refund",
    "guild_request_reward",
    "guild_shop_sale",
    "harvest",
    "nation_treasury_withdraw",
    "ruins_complete",
    "shop_sale",
    "token_sell",
];

/// gamble の理由ホワイトリスト（Web 側 GAMBLE_REASONS と同じ集合）。
pub const GAMBLE_REASONS: [&str; 7] = [
    "casino_blackjack",
    "casino_dice",
    "casino_double",
    "casino_roulette",
    "casino_slot",
    "casino_slot7",
    "horse_racing",
];

pub const AMOUNT_MIN: i64 = 1;
pub const AMOUNT_MAX: i64 = 1_000_000;
/// gamble の配当上限（Web 側 GAMBLE_PAYOUT_MAX と同じ値）。
pub const PAYOUT_MAX: i64 = 300_000_000;
pub const REASON_MAX: usize = 40;

/// ポーリング間隔（秒）: 適応ポーリングの上限（idle 時の最大間隔）。
pub const POLL_SECONDS: f64 = 1.0;
/// 全件読みを行う間隔（ms）。
pub const FULL_SCAN_INTERVAL_MS: i64 = 600_000;
/// 終端オプ（done/failed）を名前空間に残す上限（新しい順）。
pub const PRUNE_KEEP_TERMINAL: usize = 1000;
/// 計測をまとめて書き出す単位（件数 / 秒）。
pub const METRIC_FLUSH_OPS: usize = 20;
pub const METRIC_FLUSH_SECONDS: f64 = 10.0;
/// 処理がある間のポーリング間隔（秒）。
pub const POLL_BUSY_SECONDS: f64 = 0.4;
/// 1回のポーリングで処理する上限。
pub const MAX_BATCH: usize = 100;
/// claim がこの秒数を超えたら放棄されたものとして再処理可にする。
pub const CLAIM_STALE_SECONDS: f64 = 90.0;

/// transfer_coins RPC が使えないことを示すエラーコード。
pub const RPC_FALLBACK_CODES: [&str; 2] = ["42883", "RPC_NOT_ALLOWED"];

/// オプの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Spend,
    Earn,
    Transfer,
    Steal,
    Gamble,
}

impl OpKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            OpKind::Spend => "spend",
            OpKind::Earn => "earn",
            OpKind::Transfer => "transfer",
            OpKind::Steal => "steal",
            OpKind::Gamble => "gamble",
        }
    }

    fn from_str(text: &str) -> Option<OpKind> {
        match text {
            "spend" => Some(OpKind::Spend),
            "earn" => Some(OpKind::Earn),
            "transfer" => Some(OpKind::Transfer),
            "steal" => Some(OpKind::Steal),
            "gamble" => Some(OpKind::Gamble),
            _ => None,
        }
    }
}

/// 正規化済みの経済オプ（parse_op の戻り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    pub id: String,
    pub kind: OpKind,
    pub user_key: String,
    pub discord_id: String,
    pub amount: i64,
    /// 前後の空白を除いた理由。
    pub reason: String,
    /// 保存値の status（文字列でなければ None）。
    pub status: Option<String>,
    pub created_at: i64,
    /// transfer の送金先。
    pub to_discord_id: Option<String>,
    /// steal の被害者。
    pub from_discord_id: Option<String>,
    /// gamble の確定配当の総額。
    pub payout: Option<i64>,
    /// gamble のベット先払い済みフラグ（保存値が真のときだけ true）。
    pub prepaid: bool,
}

fn is_discord_id(value: Option<&Json>) -> Option<String> {
    let text = value?.as_str()?;
    let len = text.chars().count();
    if !(5..=25).contains(&len) {
        return None;
    }
    // Python の str.isdigit は Unicode 数字も受ける
    if !text.chars().all(|c| c.is_numeric()) {
        return None;
    }
    Some(text.to_string())
}

/// 保存値をオプとして解釈する。dict でも JSON 文字列でも受ける。
/// 必須フィールドが壊れていれば None（呼び出し側で invalid_op として
/// 終端化する）。適用に必要な値だけを正規化して返す。
pub fn parse_op(raw: &Json) -> Option<Op> {
    let parsed;
    let value = match raw {
        Json::Str(text) => {
            parsed = parse_json_str(text)?;
            &parsed
        }
        other => other,
    };
    value.as_obj()?;
    let op_id = value.get("id")?.as_str()?;
    if op_id.is_empty() {
        return None;
    }
    let kind = OpKind::from_str(value.get("kind")?.as_str()?)?;
    let discord_id = is_discord_id(value.get("discordId"))?;
    let amount = value.get("amount")?.as_int()?;
    if !(AMOUNT_MIN..=AMOUNT_MAX).contains(&amount) {
        return None;
    }
    let reason_raw = value.get("reason")?.as_str()?;
    let reason = reason_raw.trim();
    let reason_len = reason.chars().count();
    if !(1..=REASON_MAX).contains(&reason_len) {
        return None;
    }
    let created_at = value.get("createdAt")?.as_int_trunc()?;
    let mut op = Op {
        id: op_id.to_string(),
        kind,
        user_key: match value.get("userKey") {
            Some(Json::Str(text)) => text.clone(),
            _ => String::new(),
        },
        discord_id,
        amount,
        reason: reason.to_string(),
        status: match value.get("status") {
            Some(Json::Str(text)) => Some(text.clone()),
            _ => None,
        },
        created_at,
        to_discord_id: None,
        from_discord_id: None,
        payout: None,
        prepaid: false,
    };
    match kind {
        OpKind::Transfer => {
            let to_id = is_discord_id(value.get("toDiscordId"))?;
            if to_id == op.discord_id {
                return None;
            }
            op.to_discord_id = Some(to_id);
        }
        OpKind::Steal => {
            let from_id = is_discord_id(value.get("fromDiscordId"))?;
            if from_id == op.discord_id {
                return None;
            }
            op.from_discord_id = Some(from_id);
        }
        OpKind::Gamble => {
            let payout = value.get("payout")?.as_int()?;
            if !(0..=PAYOUT_MAX).contains(&payout) {
                return None;
            }
            op.payout = Some(payout);
            if matches!(value.get("prepaid"), Some(Json::Bool(true))) {
                op.prepaid = true;
            }
        }
        _ => {}
    }
    Some(op)
}

impl Op {
    /// Python 版の正規化済み dict と同じ形の JSON に戻す。
    pub fn to_json(&self) -> Json {
        let mut pairs: Vec<(String, Json)> = vec![
            ("id".to_string(), Json::Str(self.id.clone())),
            (
                "kind".to_string(),
                Json::Str(self.kind.as_str().to_string()),
            ),
            ("userKey".to_string(), Json::Str(self.user_key.clone())),
            ("discordId".to_string(), Json::Str(self.discord_id.clone())),
            ("amount".to_string(), Json::Int(self.amount)),
            ("reason".to_string(), Json::Str(self.reason.clone())),
            (
                "status".to_string(),
                match &self.status {
                    Some(text) => Json::Str(text.clone()),
                    None => Json::Null,
                },
            ),
            ("createdAt".to_string(), Json::Int(self.created_at)),
        ];
        if let Some(to_id) = &self.to_discord_id {
            pairs.push(("toDiscordId".to_string(), Json::Str(to_id.clone())));
        }
        if let Some(from_id) = &self.from_discord_id {
            pairs.push(("fromDiscordId".to_string(), Json::Str(from_id.clone())));
        }
        if let Some(payout) = self.payout {
            pairs.push(("payout".to_string(), Json::Int(payout)));
        }
        if self.prepaid {
            pairs.push(("prepaid".to_string(), Json::Bool(true)));
        }
        Json::Obj(pairs)
    }
}

/// 元のレコード（未知フィールド含む）に正規化済みフィールドを重ね、
/// status を "pending" に戻す（claim 書き込み時の土台）。
pub fn merged_record(raw: &Json, op: &Op) -> Json {
    let mut base: Vec<(String, Json)> = Vec::new();
    let source = match raw {
        Json::Str(text) => parse_json_str(text),
        other => Some(other.clone()),
    };
    if let Some(Json::Obj(pairs)) = source {
        base = pairs;
    }
    if let Json::Obj(pairs) = op.to_json() {
        for (key, value) in pairs {
            obj_set(&mut base, &key, value);
        }
    }
    obj_set(&mut base, "status", Json::Str("pending".to_string()));
    Json::Obj(base)
}

/// 適用候補（pending で claim が無い/古いもの）を古い順に limit 件返す。
/// 戻り値は (キー, 生の保存値)。解釈できない pending は呼び出し側で
/// invalid_op として終端化するために生のまま含める。
pub fn select_pending(
    records: &[(String, Json)],
    now_ms: i64,
    limit: usize,
) -> Vec<(String, Json)> {
    let mut candidates: Vec<(String, Json, i64)> = Vec::new();
    for (key, raw) in records {
        let parsed;
        let value = match raw {
            Json::Str(text) => match parse_json_str(text) {
                Some(v) => {
                    parsed = v;
                    &parsed
                }
                None => {
                    candidates.push((key.clone(), raw.clone(), 0));
                    continue;
                }
            },
            other => other,
        };
        let Some(_) = value.as_obj() else {
            candidates.push((key.clone(), raw.clone(), 0));
            continue;
        };
        if value.get("status").and_then(Json::as_str) != Some("pending") {
            continue;
        }
        if let Some(claim) = value.get("claim").filter(|c| c.as_obj().is_some()) {
            if let Some(claimed_at) = claim.get("at").and_then(Json::as_int_trunc) {
                if now_ms - claimed_at < (CLAIM_STALE_SECONDS * 1000.0) as i64 {
                    continue;
                }
            }
        }
        let sort_key = value
            .get("createdAt")
            .and_then(Json::as_int_trunc)
            .unwrap_or(0);
        candidates.push((key.clone(), raw.clone(), sort_key));
    }
    candidates.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    candidates
        .into_iter()
        .take(limit)
        .map(|(key, raw, _)| (key, raw))
        .collect()
}

/// 適用台帳のエントリ。
#[derive(Debug, Clone, PartialEq)]
pub enum AppliedEntry {
    /// 適用中（成否が曖昧。再適用せず apply_uncertain へ倒す）。
    Applying,
    Applied {
        applied_amount: i64,
        metric_recorded: bool,
    },
    Failed {
        error: String,
    },
}

/// 台帳エントリを解釈する。無い場合は None。
/// 壊れているエントリは Applying 扱いにする（成否が曖昧＝再適用せず
/// apply_uncertain へ倒す。壊れた台帳を「無かったこと」にして
/// 再適用するのが一番危ないため）。
pub fn parse_applied(raw: Option<&Json>) -> Option<AppliedEntry> {
    let raw = raw?;
    let parsed;
    let value = match raw {
        Json::Str(text) => match parse_json_str(text) {
            Some(v) => {
                parsed = v;
                &parsed
            }
            None => return Some(AppliedEntry::Applying),
        },
        other => other,
    };
    let Some(_) = value.as_obj() else {
        return Some(AppliedEntry::Applying);
    };
    match value.get("status").and_then(Json::as_str) {
        Some("applying") => Some(AppliedEntry::Applying),
        Some("applied") => Some(AppliedEntry::Applied {
            applied_amount: value
                .get("appliedAmount")
                .and_then(Json::as_int)
                .unwrap_or(0),
            metric_recorded: matches!(value.get("metricRecorded"), Some(Json::Bool(true))),
        }),
        Some("failed") => Some(AppliedEntry::Failed {
            error: match value.get("error") {
                Some(Json::Str(text)) if !text.is_empty() => text.clone(),
                _ => "apply_failed".to_string(),
            },
        }),
        _ => Some(AppliedEntry::Applying),
    }
}

/// 日次経済集計の1日分（Python 版の record dict と 1:1）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MetricRecord {
    pub earn: BTreeMap<String, i64>,
    pub spend: BTreeMap<String, i64>,
    pub bankroll: Option<i64>,
}

impl MetricRecord {
    /// 保存値の掃除: earn/spend は数値の値だけを int 化して取り込み、
    /// bankroll は数値だけを取り込む。
    pub fn from_json(raw: &Json) -> Self {
        let mut record = MetricRecord::default();
        let Some(_) = raw.as_obj() else {
            return record;
        };
        if let Some(n) = raw.get("bankroll").and_then(Json::as_int_trunc) {
            record.bankroll = Some(n);
        }
        let clean_map = |key: &str| -> BTreeMap<String, i64> {
            let mut out = BTreeMap::new();
            if let Some(Json::Obj(pairs)) = raw.get(key) {
                for (name, value) in pairs {
                    if let Some(n) = value.as_int_trunc() {
                        out.insert(name.clone(), n);
                    }
                }
            }
            out
        };
        record.earn = clean_map("earn");
        record.spend = clean_map("spend");
        record
    }

    pub fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("earn".to_string(), map_to_json(&self.earn)),
            ("spend".to_string(), map_to_json(&self.spend)),
            (
                "bankroll".to_string(),
                match self.bankroll {
                    Some(n) => Json::Int(n),
                    None => Json::Null,
                },
            ),
        ])
    }
}

/// 日次経済集計に1オプぶんを足す（純粋関数）。
/// earn は理由別に実適用額、spend も理由別。gamble はベットを
/// casino_bet、配当を casino_payout として分けて数える。
/// transfer / steal は内部移動なので数えない。
pub fn apply_metric(
    record: Option<&Json>,
    kind: OpKind,
    reason: &str,
    bet_amount: i64,
    applied: i64,
    bankroll: Option<i64>,
) -> MetricRecord {
    let mut out = match record {
        Some(raw) => MetricRecord::from_json(raw),
        None => MetricRecord::default(),
    };
    let reason = if reason.is_empty() { "unknown" } else { reason };
    match kind {
        OpKind::Earn => {
            *out.earn.entry(reason.to_string()).or_insert(0) += applied;
        }
        OpKind::Spend => {
            *out.spend.entry(reason.to_string()).or_insert(0) += applied;
        }
        OpKind::Gamble => {
            *out.spend.entry("casino_bet".to_string()).or_insert(0) += bet_amount;
            *out.earn.entry("casino_payout".to_string()).or_insert(0) += applied;
        }
        OpKind::Transfer | OpKind::Steal => {}
    }
    if let Some(bankroll) = bankroll {
        out.bankroll = Some(bankroll);
    }
    out
}

/// gamble の金額計算: 実際に払う総額と、還流する損失額。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GambleSettlement {
    /// wallet へ入金する総額（ベット分＋確保できた利益分）。
    pub credit_amount: i64,
    /// 負けとして add_loss で還流する額。
    pub loss_to_recycle: i64,
}

/// カジノの1プレイの金額計算（_apply_gamble の計算部）。
/// `house_paid` は pay_house(profit) で確保できた利益分（profit が
/// 0 のときは呼ばれないので 0 が渡る前提。payout <= bet のときは
/// 利益分として数えない）。
/// - 負け（payout = 0）: ベット全額を還流し、払いは 0。
/// - 先払い精算の部分返し（prepaid かつ payout < bet）: 戻らなかった
///   分を負けとして還流する。
/// - 当たり: ベット分（自分の金）＋確保できた利益分だけを払う。
pub fn gamble_settlement(
    bet: i64,
    payout: i64,
    prepaid: bool,
    house_paid: i64,
) -> GambleSettlement {
    if payout <= 0 {
        return GambleSettlement {
            credit_amount: 0,
            loss_to_recycle: bet,
        };
    }
    let loss_to_recycle = if prepaid && payout < bet {
        bet - payout
    } else {
        0
    };
    let house_paid = if payout > bet { house_paid } else { 0 };
    GambleSettlement {
        credit_amount: payout.min(bet) + house_paid,
        loss_to_recycle,
    }
}

/// 次のポーリングまでの間隔を決める（適応ポーリングの純粋関数）。
/// - バッチ上限まで処理したら間隔ゼロで即座に次バッチを回す。
/// - 1件以上処理したら短間隔（POLL_BUSY_SECONDS）にする。
/// - 何も無ければ前回間隔を倍々にし、上限 POLL_SECONDS まで backoff する。
pub fn next_poll_delay(handled: usize, previous: f64) -> f64 {
    if handled >= MAX_BATCH {
        return 0.0;
    }
    if handled > 0 {
        return POLL_BUSY_SECONDS;
    }
    POLL_SECONDS.min(POLL_BUSY_SECONDS.max(previous * 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::circulation::parse_json_str;

    fn j(text: &str) -> Json {
        parse_json_str(text).expect("json")
    }

    const GOOD: &str = r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": " harvest ", "createdAt": 1700000000000, "status": "pending", "userKey": "u1"}"#;

    #[test]
    fn constants_match() {
        assert_eq!(NAMESPACE, "worldbox_economy");
        assert_eq!(APPLIED_NAMESPACE, "worldbox_economy_applied");
        assert_eq!(AMOUNT_MIN, 1);
        assert_eq!(AMOUNT_MAX, 1_000_000);
        assert_eq!(PAYOUT_MAX, 300_000_000);
        assert_eq!(REASON_MAX, 40);
        assert_eq!(MAX_BATCH, 100);
        assert_eq!(CLAIM_STALE_SECONDS, 90.0);
        assert_eq!(PRUNE_KEEP_TERMINAL, 1000);
        assert_eq!(EARN_REASONS.len(), 16);
        assert!(EARN_REASONS.contains(&"harvest"));
        assert!(EARN_REASONS.contains(&"token_sell"));
        assert_eq!(GAMBLE_REASONS.len(), 7);
        assert!(GAMBLE_REASONS.contains(&"casino_slot"));
        assert!(GAMBLE_REASONS.contains(&"horse_racing"));
        assert!(RPC_FALLBACK_CODES.contains(&"RPC_NOT_ALLOWED"));
        assert!(RPC_FALLBACK_CODES.contains(&"42883"));
    }

    #[test]
    fn parse_op_oracle() {
        let op = parse_op(&j(GOOD)).expect("op");
        assert_eq!(op.id, "op1");
        assert_eq!(op.kind, OpKind::Earn);
        assert_eq!(op.user_key, "u1");
        assert_eq!(op.discord_id, "123456789012345678");
        assert_eq!(op.amount, 500);
        // reason は trim される
        assert_eq!(op.reason, "harvest");
        assert_eq!(op.status.as_deref(), Some("pending"));
        assert_eq!(op.created_at, 1_700_000_000_000);
        // JSON 文字列でも受ける
        let via_str = parse_op(&Json::Str(GOOD.to_string())).expect("op");
        assert_eq!(via_str, op);
        // createdAt の float は int 化（切り捨て）
        let float_created = j(
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1700000000000.9}"#,
        );
        assert_eq!(
            parse_op(&float_created).expect("op").created_at,
            1_700_000_000_000
        );
    }

    #[test]
    fn parse_op_rejects() {
        let bad = [
            // amount が bool
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": true, "reason": "harvest", "createdAt": 1}"#,
            // amount が 0 / 上限超え
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 0, "reason": "harvest", "createdAt": 1}"#,
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 1000001, "reason": "harvest", "createdAt": 1}"#,
            // amount が float（Python では int でないので不可）
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500.0, "reason": "harvest", "createdAt": 1}"#,
            // kind が未知
            r#"{"id": "op1", "kind": "xfer", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1}"#,
            // discordId が短い
            r#"{"id": "op1", "kind": "earn", "discordId": "1234", "amount": 500, "reason": "harvest", "createdAt": 1}"#,
            // reason が長すぎる・空白だけ
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "createdAt": 1}"#,
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": "   ", "createdAt": 1}"#,
            // id が空
            r#"{"id": "", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1}"#,
        ];
        for text in bad {
            assert_eq!(parse_op(&j(text)), None, "input={text}");
        }
        assert_eq!(parse_op(&j("42")), None);
        assert_eq!(parse_op(&Json::Str("{bad json".to_string())), None);
    }

    #[test]
    fn parse_op_kind_specific() {
        // transfer: 相手が必須で、自分自身は不可
        let transfer = j(
            r#"{"id": "op1", "kind": "transfer", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1, "toDiscordId": "223456789012345678"}"#,
        );
        let op = parse_op(&transfer).expect("op");
        assert_eq!(op.to_discord_id.as_deref(), Some("223456789012345678"));
        let self_transfer = j(
            r#"{"id": "op1", "kind": "transfer", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1, "toDiscordId": "123456789012345678"}"#,
        );
        assert_eq!(parse_op(&self_transfer), None);
        // steal: 被害者が必須
        let steal = j(
            r#"{"id": "op1", "kind": "steal", "discordId": "123456789012345678", "amount": 500, "reason": "harvest", "createdAt": 1, "fromDiscordId": "223456789012345678"}"#,
        );
        assert_eq!(
            parse_op(&steal).expect("op").from_discord_id.as_deref(),
            Some("223456789012345678")
        );
        // gamble: payout の範囲と prepaid の真値だけを見る
        let gamble = j(
            r#"{"id": "op1", "kind": "gamble", "discordId": "123456789012345678", "amount": 500, "reason": "casino_slot", "createdAt": 1, "payout": 1000, "prepaid": true}"#,
        );
        let op = parse_op(&gamble).expect("op");
        assert_eq!(op.payout, Some(1000));
        assert!(op.prepaid);
        let gamble_over = j(
            r#"{"id": "op1", "kind": "gamble", "discordId": "123456789012345678", "amount": 500, "reason": "casino_slot", "createdAt": 1, "payout": 300000001}"#,
        );
        assert_eq!(parse_op(&gamble_over), None);
        let gamble_not_prepaid = j(
            r#"{"id": "op1", "kind": "gamble", "discordId": "123456789012345678", "amount": 500, "reason": "casino_slot", "createdAt": 1, "payout": 1000, "prepaid": false}"#,
        );
        assert!(!parse_op(&gamble_not_prepaid).expect("op").prepaid);
    }

    #[test]
    fn select_pending_oracle() {
        let records: Vec<(String, Json)> = vec![
            ("b".into(), j(r#"{"status": "pending", "createdAt": 200}"#)),
            ("a".into(), j(r#"{"status": "pending", "createdAt": 100}"#)),
            ("c".into(), j(r#"{"status": "done", "createdAt": 50}"#)),
            (
                "d".into(),
                j(
                    r#"{"status": "pending", "createdAt": 150, "claim": {"token": "t", "at": 1000000}}"#,
                ),
            ),
            ("e".into(), Json::Str("not json".to_string())),
            ("f".into(), j(r#"{"status": "pending"}"#)),
            (
                "g".into(),
                Json::Str(r#"{"status": "pending", "createdAt": 120}"#.to_string()),
            ),
        ];
        // claim から 89 秒: d は claim が新しいので外れる。壊れた値は
        // invalid_op 終端化の候補として先頭（sort_key 0）に残る
        let keys: Vec<String> = select_pending(&records, 1_089_000, MAX_BATCH)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, ["e", "f", "a", "g", "b"]);
        // claim から 90 秒: d も候補に戻る
        let keys: Vec<String> = select_pending(&records, 1_090_000, MAX_BATCH)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, ["e", "f", "a", "g", "d", "b"]);
        // limit
        let keys: Vec<String> = select_pending(&records, 1_090_000, 2)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, ["e", "f"]);
    }

    #[test]
    fn parse_applied_oracle() {
        assert_eq!(parse_applied(None), None);
        // 壊れた値は applying 扱い
        assert_eq!(
            parse_applied(Some(&Json::Str("{bad".to_string()))),
            Some(AppliedEntry::Applying)
        );
        assert_eq!(
            parse_applied(Some(&j(r#"{"status": "zzz"}"#))),
            Some(AppliedEntry::Applying)
        );
        assert_eq!(
            parse_applied(Some(&j(
                r#"{"status": "applied", "appliedAmount": 42, "metricRecorded": true}"#
            ))),
            Some(AppliedEntry::Applied {
                applied_amount: 42,
                metric_recorded: true
            })
        );
        // appliedAmount が bool なら 0
        assert_eq!(
            parse_applied(Some(&j(r#"{"status": "applied", "appliedAmount": true}"#))),
            Some(AppliedEntry::Applied {
                applied_amount: 0,
                metric_recorded: false
            })
        );
        // error が空なら apply_failed
        assert_eq!(
            parse_applied(Some(&j(r#"{"status": "failed", "error": ""}"#))),
            Some(AppliedEntry::Failed {
                error: "apply_failed".to_string()
            })
        );
        assert_eq!(
            parse_applied(Some(&j(
                r#"{"status": "failed", "error": "insufficient_funds"}"#
            ))),
            Some(AppliedEntry::Failed {
                error: "insufficient_funds".to_string()
            })
        );
    }

    #[test]
    fn apply_metric_oracle() {
        // earn: 理由別に実適用額
        let record = apply_metric(None, OpKind::Earn, "harvest", 0, 300, None);
        assert_eq!(record.earn.get("harvest"), Some(&300));
        assert_eq!(record.bankroll, None);
        // gamble: ベットと配当を分けて数える。既存レコードへ加算
        let existing = j(r#"{"earn": {"harvest": 5}, "spend": {}, "bankroll": 10}"#);
        let record = apply_metric(
            Some(&existing),
            OpKind::Gamble,
            "casino_slot",
            200,
            450,
            Some(999),
        );
        assert_eq!(record.earn.get("harvest"), Some(&5));
        assert_eq!(record.earn.get("casino_payout"), Some(&450));
        assert_eq!(record.spend.get("casino_bet"), Some(&200));
        assert_eq!(record.bankroll, Some(999));
        // transfer は数えない
        let existing = j(r#"{"earn": {}, "spend": {}}"#);
        let record = apply_metric(Some(&existing), OpKind::Transfer, "x", 0, 100, None);
        assert!(record.earn.is_empty() && record.spend.is_empty());
        // 壊れたレコードの掃除: 数値でない値は落ち、float は int 化される
        let existing = j(r#"{"earn": {"a": "x", "b": 3.9}, "bankroll": "z"}"#);
        let record = apply_metric(Some(&existing), OpKind::Spend, "shop", 0, 7, None);
        assert_eq!(record.earn.get("b"), Some(&3));
        assert_eq!(record.earn.get("a"), None);
        assert_eq!(record.spend.get("shop"), Some(&7));
        assert_eq!(record.bankroll, None);
        // 理由が空なら unknown
        let record = apply_metric(None, OpKind::Earn, "", 0, 5, None);
        assert_eq!(record.earn.get("unknown"), Some(&5));
    }

    #[test]
    fn gamble_settlement_cases() {
        // 負け: ベット全額が還流、払い 0
        assert_eq!(
            gamble_settlement(500, 0, false, 0),
            GambleSettlement {
                credit_amount: 0,
                loss_to_recycle: 500
            }
        );
        // 当たり（利益分は確保できた分だけ）: 500 + 300
        assert_eq!(
            gamble_settlement(500, 1000, false, 300),
            GambleSettlement {
                credit_amount: 800,
                loss_to_recycle: 0
            }
        );
        // バンクロールが空なら利益分は 0 でベット分だけ戻る
        assert_eq!(
            gamble_settlement(500, 1000, false, 0),
            GambleSettlement {
                credit_amount: 500,
                loss_to_recycle: 0
            }
        );
        // 先払い精算の部分返し: 戻らなかった 300 を還流
        assert_eq!(
            gamble_settlement(500, 200, true, 0),
            GambleSettlement {
                credit_amount: 200,
                loss_to_recycle: 300
            }
        );
        // 先払いで配当がベット以上なら還流なし
        assert_eq!(
            gamble_settlement(500, 700, true, 100),
            GambleSettlement {
                credit_amount: 600,
                loss_to_recycle: 0
            }
        );
        // 先払いでも負けは全額還流
        assert_eq!(
            gamble_settlement(500, 0, true, 0),
            GambleSettlement {
                credit_amount: 0,
                loss_to_recycle: 500
            }
        );
    }

    #[test]
    fn next_poll_delay_oracle() {
        // Python 原本の実測
        let cases: [(usize, f64, f64); 7] = [
            (0, 0.4, 0.8),
            (0, 0.5, 1.0),
            (0, 1.0, 1.0),
            (1, 0.4, 0.4),
            (99, 0.4, 0.4),
            (100, 0.4, 0.0),
            (0, 0.1, 0.4),
        ];
        for (handled, previous, expected) in cases {
            assert_eq!(next_poll_delay(handled, previous), expected);
        }
    }

    #[test]
    fn merged_record_keeps_unknown_fields() {
        let raw = j(
            r#"{"id": "op1", "kind": "earn", "discordId": "123456789012345678", "amount": 500, "reason": " harvest ", "createdAt": 5, "status": "done", "extra": "keep"}"#,
        );
        let op = parse_op(&raw).expect("op");
        let merged = merged_record(&raw, &op);
        assert_eq!(merged.get("extra"), Some(&Json::Str("keep".to_string())));
        // 正規化済みフィールドで上書きされ、status は pending に戻る
        assert_eq!(
            merged.get("reason"),
            Some(&Json::Str("harvest".to_string()))
        );
        assert_eq!(
            merged.get("status"),
            Some(&Json::Str("pending".to_string()))
        );
    }
}
