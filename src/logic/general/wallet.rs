//! ウォレット（コイン残高・送金・ランキング）の計算部。
//! 元: core/general/wallet/cog.py
//!
//! ここでは DB アクセスそのもの（CAS の実書き込み・RPC 呼び出し）は
//! 対象外とし、次を移植する:
//! - 総合資産ランキングの合算・並び替え（compute_asset_ranking）
//! - 送金の事前検証（prison / 金額 / 送金先の順序と文言）
//! - 残高変更の CAS リトライループ（ストアはトレイトで注入）
//! - transfer_coins RPC 応答の解釈
//! - 管理者コイン設定の検証と変更量計算
//!
//! Python 版との差分:
//! - _change_balance の DB 読み書きは BalanceStore トレイト越しに行う。
//! - RPC 応答は最小 Json 型（JsonValue）で受ける。

use std::collections::BTreeMap;

pub const COIN_BOARD_FILENAME: &str = "coin_leaderboard.png";
pub const ASSET_BOARD_FILENAME: &str = "asset_leaderboard.png";
pub const COIN_ACCENT: (u8, u8, u8) = (217, 164, 32);
pub const ASSET_ACCENT: (u8, u8, u8) = (13, 148, 136);

pub const COIN_SETTER_USER_ID: u64 = 1320705325686587408;
/// まだ行がないユーザーに最初に渡す残高（経済リセットの一律残高と一致）。
pub const NEW_USER_BALANCE: i64 = 10_000;
/// 残高を書き換えるときに、ほかの処理と同時に更新されて食い違った
/// 場合の再試行回数。
pub const BALANCE_UPDATE_ATTEMPTS: usize = 5;

pub const COIN_FILENAME: &str = "coin.png";
pub const COIN_COLOR: u32 = 0xf1c40f;

// 送金まわりの文言（元: core/support/messages.py）。
pub const PAY_MIN_AMOUNT: &str = "1コイン以上を指定してください。";
pub const PAY_TO_SELF: &str = "自分自身に送金することはできません。";
pub const PAY_TO_BOT: &str = "Bot には送金できません。";

/// 数値を3桁区切りで整形する（Python の f"{n:,}"）。
pub fn fmt_thousands(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// 符号付き3桁区切り（Python の f"{n:+,}"）。
pub fn fmt_signed_thousands(value: i64) -> String {
    if value >= 0 {
        format!("+{}", fmt_thousands(value))
    } else {
        fmt_thousands(value)
    }
}

// ============================================================
// 総合資産ランキング
// ============================================================

/// 総合資産ランキングの1行。
#[derive(Debug, Clone, PartialEq)]
pub struct AssetRow {
    pub user_id: String,
    pub balance: i64,
    pub token_value: i64,
    pub total: i64,
}

/// 総合資産ランキング（S6-6）: 残高＋トークン時価の合算で並べる。
/// token_balances は {user_id: 保有AGA数}、rate は現在レート
/// （1 AGA = rate AGO）。トークン時価は小数切り捨て。
/// アイテムの売却額は含めない（仕様どおり）。
pub fn compute_asset_ranking(
    balances: &BTreeMap<String, i64>,
    token_balances: &BTreeMap<String, f64>,
    rate: f64,
    limit: i64,
) -> Vec<AssetRow> {
    let mut user_ids: Vec<&str> = balances.keys().map(|k| k.as_str()).collect();
    for key in token_balances.keys() {
        if !balances.contains_key(key) {
            user_ids.push(key.as_str());
        }
    }
    let mut rows: Vec<AssetRow> = user_ids
        .into_iter()
        .map(|uid| {
            let balance = balances.get(uid).copied().unwrap_or(0);
            let tokens = token_balances.get(uid).copied().unwrap_or(0.0);
            // Python の int() は0方向への切り捨て。
            let token_value = (tokens * rate) as i64;
            AssetRow {
                user_id: uid.to_string(),
                balance,
                token_value,
                total: balance + token_value,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.total
            .cmp(&a.total)
            .then_with(|| a.user_id.cmp(&b.user_id))
    });
    rows.truncate(limit.max(0) as usize);
    rows
}

// ============================================================
// 送金の事前検証
// ============================================================

/// 送金前の検証（WalletCog.pay の冒頭チェック）。
/// prison ブロック文がある場合はそれを最優先で返す（E-8a の再チェック）。
/// 問題が無ければ Ok(())。
pub fn validate_pay(
    amount: i64,
    is_self: bool,
    receiver_is_bot: bool,
    prison_block_message: Option<&str>,
) -> Result<(), String> {
    if let Some(message) = prison_block_message {
        return Err(message.to_string());
    }
    if amount <= 0 {
        return Err(PAY_MIN_AMOUNT.to_string());
    }
    if is_self {
        return Err(PAY_TO_SELF.to_string());
    }
    if receiver_is_bot {
        return Err(PAY_TO_BOT.to_string());
    }
    Ok(())
}

// ============================================================
// 残高変更（CAS リトライ）
// ============================================================

/// 残高ストアの抽象（DB 実アクセスは配線側が実装する）。
/// cas_update / insert_user は「書き込みが反映されたか」を返す。
pub trait BalanceStore {
    /// 行が無ければ None。
    fn read_balance(&mut self, user_id: &str) -> Option<i64>;
    /// old と一致するときだけ new へ更新し、成功したら true。
    fn cas_update(&mut self, user_id: &str, old: i64, new: i64) -> bool;
    /// 行を作成し、作成できたら true（競合で作れなかったら false）。
    fn insert_user(&mut self, user_id: &str, balance: i64) -> bool;
}

/// change_balance の結果（Python 版の戻り値＋INSUFFICIENT センチネル）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOutcome {
    /// 成功。新しい残高。
    Updated(i64),
    /// 残高不足（INSUFFICIENT）。
    Insufficient,
    /// やり直しても書き込めなかった（None）。
    Failed,
}

/// 残高に delta を足す。読んだ残高から変わっていないときだけ書き込み、
/// 変わっていたら読み直す。create_with を指定すると、行がない
/// ユーザーをその残高で作ってから delta を足す。
pub fn change_balance(
    store: &mut dyn BalanceStore,
    user_id: &str,
    delta: i64,
    require_funds: bool,
    create_with: Option<i64>,
) -> ChangeOutcome {
    for _ in 0..BALANCE_UPDATE_ATTEMPTS {
        match store.read_balance(user_id) {
            None => {
                if require_funds {
                    return ChangeOutcome::Insufficient;
                }
                let Some(base) = create_with else {
                    return ChangeOutcome::Failed;
                };
                let new_balance = base + delta;
                if store.insert_user(user_id, new_balance) {
                    return ChangeOutcome::Updated(new_balance);
                }
                // 同時に別の処理が行を作った場合など。読み直してやり直す。
            }
            Some(old_balance) => {
                let new_balance = old_balance + delta;
                if require_funds && new_balance < 0 {
                    return ChangeOutcome::Insufficient;
                }
                if store.cas_update(user_id, old_balance, new_balance) {
                    return ChangeOutcome::Updated(new_balance);
                }
            }
        }
    }
    ChangeOutcome::Failed
}

/// 残高の読み取り結果の解決（行が無いユーザーは missing_balance。
/// 行は作らない）。
pub fn balance_or_missing(read: Option<i64>, missing_balance: i64) -> i64 {
    read.unwrap_or(missing_balance)
}

// ============================================================
// transfer_coins RPC 応答の解釈
// ============================================================

/// RPC 応答を受けるための最小 Json 型。
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

/// transfer_coins RPC の応答から送金後の送り手残高を取り出す。
/// RPC が返す NULL は「関数なし」を表すため成功扱いにしない。
pub fn parse_transfer_response(data: &JsonValue) -> Result<i64, String> {
    let mut current = data;
    loop {
        match current {
            JsonValue::Null => {
                return Err("transfer_coins returned no balance".to_string());
            }
            JsonValue::List(items) => {
                let Some(first) = items.first() else {
                    return Err("transfer_coins returned no balance".to_string());
                };
                current = first;
            }
            JsonValue::Object(map) => {
                let Some(next) = map.get("balance") else {
                    return Err("transfer_coins returned no balance".to_string());
                };
                current = next;
            }
            JsonValue::Int(value) => return Ok(*value),
            // Python の int(float) は0方向への切り捨て。
            JsonValue::Float(value) => return Ok(*value as i64),
            _ => return Err("transfer_coins returned no balance".to_string()),
        }
    }
}

// ============================================================
// 管理者コイン設定（!coin）
// ============================================================

/// !coin の事前検証（権限と金額の下限）。問題が無ければ Ok(())。
pub fn validate_coin_set(user_id: u64, amount: i64) -> Result<(), String> {
    if user_id != COIN_SETTER_USER_ID {
        return Err("このコマンドを実行する権限がありません。".to_string());
    }
    if amount < 0 {
        return Err("コインは0以上の数値で指定してください。".to_string());
    }
    Ok(())
}

/// 設定完了メッセージ（変更量は符号付きで表示する）。
pub fn coin_set_message(old_balance: i64, amount: i64) -> String {
    let delta = amount - old_balance;
    format!(
        "コインを **{} AGO** に設定しました（変更: {} AGO）。",
        fmt_thousands(amount),
        fmt_signed_thousands(delta)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balances() -> BTreeMap<String, i64> {
        BTreeMap::from([
            ("111".to_string(), 5000),
            ("222".to_string(), 3000),
            ("333".to_string(), 100),
        ])
    }

    fn tokens() -> BTreeMap<String, f64> {
        BTreeMap::from([
            ("111".to_string(), 2.0),
            ("222".to_string(), 10.5),
            ("444".to_string(), 7.0),
        ])
    }

    #[test]
    fn asset_ranking_matches_python() {
        // Python 原本の実測（rate=333.3）。
        let rows = compute_asset_ranking(&balances(), &tokens(), 333.3, 10);
        let got: Vec<(&str, i64, i64, i64)> = rows
            .iter()
            .map(|r| (r.user_id.as_str(), r.balance, r.token_value, r.total))
            .collect();
        assert_eq!(
            got,
            [
                ("222", 3000, 3499, 6499),
                ("111", 5000, 666, 5666),
                ("444", 0, 2333, 2333),
                ("333", 100, 0, 100),
            ]
        );
        let limited = compute_asset_ranking(&balances(), &tokens(), 333.3, 2);
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0].user_id, "222");
        let zero = compute_asset_ranking(
            &BTreeMap::from([("9".to_string(), 10)]),
            &BTreeMap::from([("9".to_string(), 5.0)]),
            0.0,
            10,
        );
        assert_eq!(zero[0].token_value, 0);
        assert_eq!(zero[0].total, 10);
    }

    #[test]
    fn pay_validation_order() {
        assert_eq!(
            validate_pay(100, false, false, Some("逮捕中です")).unwrap_err(),
            "逮捕中です"
        );
        assert_eq!(
            validate_pay(0, false, false, None).unwrap_err(),
            PAY_MIN_AMOUNT
        );
        assert_eq!(
            validate_pay(-5, true, true, None).unwrap_err(),
            PAY_MIN_AMOUNT
        );
        assert_eq!(
            validate_pay(100, true, false, None).unwrap_err(),
            PAY_TO_SELF
        );
        assert_eq!(
            validate_pay(100, false, true, None).unwrap_err(),
            PAY_TO_BOT
        );
        assert!(validate_pay(100, false, false, None).is_ok());
    }

    struct FakeStore {
        row: Option<i64>,
        cas_failures: usize,
        insert_fails: bool,
    }

    impl BalanceStore for FakeStore {
        fn read_balance(&mut self, _user_id: &str) -> Option<i64> {
            self.row
        }
        fn cas_update(&mut self, _user_id: &str, old: i64, new: i64) -> bool {
            if self.cas_failures > 0 {
                self.cas_failures -= 1;
                return false;
            }
            if self.row == Some(old) {
                self.row = Some(new);
                true
            } else {
                false
            }
        }
        fn insert_user(&mut self, _user_id: &str, balance: i64) -> bool {
            if self.insert_fails || self.row.is_some() {
                return false;
            }
            self.row = Some(balance);
            true
        }
    }

    #[test]
    fn change_balance_paths() {
        // 通常の加算。
        let mut store = FakeStore {
            row: Some(100),
            cas_failures: 0,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", 50, false, None),
            ChangeOutcome::Updated(150)
        );
        // 残高不足。
        let mut store = FakeStore {
            row: Some(100),
            cas_failures: 0,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", -150, true, None),
            ChangeOutcome::Insufficient
        );
        // 行が無く require_funds なら不足。
        let mut store = FakeStore {
            row: None,
            cas_failures: 0,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", -10, true, Some(NEW_USER_BALANCE)),
            ChangeOutcome::Insufficient
        );
        // 行が無ければ create_with で作ってから加算。
        let mut store = FakeStore {
            row: None,
            cas_failures: 0,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", 500, false, Some(NEW_USER_BALANCE)),
            ChangeOutcome::Updated(10_500)
        );
        // 行が無く create_with も無ければ失敗。
        let mut store = FakeStore {
            row: None,
            cas_failures: 0,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", 500, false, None),
            ChangeOutcome::Failed
        );
        // CAS が競合し続けると試行回数を使い切って失敗。
        let mut store = FakeStore {
            row: Some(100),
            cas_failures: 99,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", 1, false, None),
            ChangeOutcome::Failed
        );
        // CAS が途中で通れば成功。
        let mut store = FakeStore {
            row: Some(100),
            cas_failures: 2,
            insert_fails: false,
        };
        assert_eq!(
            change_balance(&mut store, "u", 1, false, None),
            ChangeOutcome::Updated(101)
        );
    }

    #[test]
    fn transfer_response_parsing() {
        assert_eq!(parse_transfer_response(&JsonValue::Int(4200)), Ok(4200));
        assert_eq!(
            parse_transfer_response(&JsonValue::List(vec![JsonValue::Int(7)])),
            Ok(7)
        );
        let mut map = BTreeMap::new();
        map.insert("balance".to_string(), JsonValue::Int(99));
        assert_eq!(parse_transfer_response(&JsonValue::Object(map)), Ok(99));
        assert!(parse_transfer_response(&JsonValue::Null).is_err());
        assert!(parse_transfer_response(&JsonValue::List(vec![])).is_err());
        assert!(parse_transfer_response(&JsonValue::Object(BTreeMap::new())).is_err());
    }

    #[test]
    fn coin_set_rules() {
        assert!(validate_coin_set(COIN_SETTER_USER_ID, 100).is_ok());
        assert_eq!(
            validate_coin_set(123, 100).unwrap_err(),
            "このコマンドを実行する権限がありません。"
        );
        assert_eq!(
            validate_coin_set(COIN_SETTER_USER_ID, -1).unwrap_err(),
            "コインは0以上の数値で指定してください。"
        );
        assert_eq!(
            coin_set_message(3000, 10000),
            "コインを **10,000 AGO** に設定しました（変更: +7,000 AGO）。"
        );
        assert_eq!(
            coin_set_message(3000, 1500),
            "コインを **1,500 AGO** に設定しました（変更: -1,500 AGO）。"
        );
    }

    #[test]
    fn formatting_and_missing() {
        assert_eq!(fmt_thousands(0), "0");
        assert_eq!(fmt_thousands(999), "999");
        assert_eq!(fmt_thousands(10000), "10,000");
        assert_eq!(fmt_thousands(-1234567), "-1,234,567");
        assert_eq!(fmt_signed_thousands(0), "+0");
        assert_eq!(balance_or_missing(None, NEW_USER_BALANCE), 10_000);
        assert_eq!(balance_or_missing(Some(5), NEW_USER_BALANCE), 5);
    }
}
