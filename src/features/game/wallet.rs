//! 配線層の残高ストア（ローカルウォレット）。
//! 元: core/general/wallet/cog.py の WalletCog._change_balance と
//! core/game/guess/cog.py の残高読み書き（config.db_api の users テーブル）。
//!
//! TODO(実バックエンド): 本番の残高は Supabase `users` テーブルの balance が正で、
//! 変更は WalletCog の CAS（読み直しリトライ）で競合を避ける。AGOBOT には
//! まだ DB クライアントが無いため、ここでは shared の JsonStore
//! （data/wallet_local.json）に残高を持つ LocalWallet で代替する。
//! 計算規則（CAS リトライ・残高不足の判定）は logic 側
//! （logic::general::wallet::change_balance / logic::game::guess）を使い、
//! このファイルは BalanceStore トレイトの実保存先だけを担う。
//! 実 DB へ差し替えるときは、このファイルの実装を置き換える。
//!
//! 既知の差分:
//! - guess の _get_profile は行作成時に max_box_slots=20 も入れるが、
//!   ローカル台帳は残高しか持たないため入れない（DB 配線時に戻す）。
//! - guess の取引履歴（transaction_history への insert）は DB 依存のため
//!   未実装。残高反映そのものは Python 版どおり有効にする。

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::logic::game::guess::UPDATE_ATTEMPTS;
use crate::logic::general::wallet::{change_balance, BalanceStore, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// Json の値を Python の int(balance) 相当で読む。
fn json_i64(value: &Json) -> Option<i64> {
    match value {
        Json::Int(v) => Some(*v),
        Json::Num(v) => Some(*v as i64),
        _ => None,
    }
}

/// JsonStore を BalanceStore として使うアダプタ。
/// 残高が動いたらその場で flush する（JsonStore 側も毎回 flush 設定）。
struct JsonBalanceStore<'a> {
    store: &'a mut JsonStore,
}

impl JsonBalanceStore<'_> {
    fn set_balance(&mut self, user_id: &str, balance: i64) {
        self.store.update(|root| {
            if !matches!(root, Json::Obj(_)) {
                *root = Json::Obj(Vec::new());
            }
            if let Json::Obj(pairs) = root {
                if let Some((_, v)) = pairs.iter_mut().find(|(k, _)| k == user_id) {
                    *v = Json::Int(balance);
                } else {
                    pairs.push((user_id.to_string(), Json::Int(balance)));
                }
            }
        });
        self.store.flush();
    }
}

impl BalanceStore for JsonBalanceStore<'_> {
    fn read_balance(&mut self, user_id: &str) -> Option<i64> {
        self.store.state().get(user_id).and_then(json_i64)
    }

    fn cas_update(&mut self, user_id: &str, old: i64, new: i64) -> bool {
        if self.read_balance(user_id) != Some(old) {
            return false;
        }
        self.set_balance(user_id, new);
        true
    }

    fn insert_user(&mut self, user_id: &str, balance: i64) -> bool {
        if self.store.state().get(user_id).is_some() {
            return false;
        }
        self.set_balance(user_id, balance);
        true
    }
}

/// ローカル台帳ウォレット。本体は Mutex で守った JsonStore。
pub struct LocalWallet {
    store: Mutex<JsonStore>,
}

impl LocalWallet {
    pub fn new(path: PathBuf) -> Self {
        // 残高は 1 件ごとに即 flush する（Python 版は DB へ即時反映）。
        let store = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        Self {
            store: Mutex::new(store),
        }
    }

    /// 既定の保存先（data/wallet_local.json）で開く。
    pub fn load_default() -> Self {
        Self::new(super::data_file("wallet_local.json"))
    }

    /// 現在の残高。行が無ければ None。
    pub fn balance(&self, user_id: u64) -> Option<i64> {
        let mut guard = self.store.lock().unwrap();
        let mut adapter = JsonBalanceStore { store: &mut guard };
        adapter.read_balance(&user_id.to_string())
    }

    /// 全ユーザーの残高一覧（ランキング用、バッチ BI）。
    pub fn all_balances(&self) -> Vec<(u64, i64)> {
        let guard = self.store.lock().unwrap();
        match guard.state() {
            Json::Obj(pairs) => pairs
                .iter()
                .filter_map(|(key, value)| {
                    let user_id: u64 = key.parse().ok()?;
                    json_i64(value).map(|balance| (user_id, balance))
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// WalletCog._change_balance 相当（create_with なし）。
    /// Python 版どおり、行が無いユーザーへの加算は Failed になる。
    pub fn change_balance(&self, user_id: u64, delta: i64, require_funds: bool) -> ChangeOutcome {
        self.change_balance_with(user_id, delta, require_funds, None)
    }

    /// create_with 指定版の _change_balance。
    pub fn change_balance_with(
        &self,
        user_id: u64,
        delta: i64,
        require_funds: bool,
        create_with: Option<i64>,
    ) -> ChangeOutcome {
        let mut guard = self.store.lock().unwrap();
        let mut adapter = JsonBalanceStore { store: &mut guard };
        change_balance(
            &mut adapter,
            &user_id.to_string(),
            delta,
            require_funds,
            create_with,
        )
    }

    /// guess の _get_profile 相当: 残高を返し、行が無ければ残高 0 で作る。
    pub fn get_or_create_balance(&self, user_id: u64) -> i64 {
        if let Some(balance) = self.balance(user_id) {
            return balance;
        }
        let mut guard = self.store.lock().unwrap();
        let mut adapter = JsonBalanceStore { store: &mut guard };
        if adapter.insert_user(&user_id.to_string(), 0) {
            0
        } else {
            // 同時に作られていた場合は読み直す。
            adapter.read_balance(&user_id.to_string()).unwrap_or(0)
        }
    }

    /// guess の _apply_delta 相当: 直前に読み直して delta を反映し、
    /// 残高はマイナスにしない。反映できたら (実際の増減, 新しい残高)。
    /// TODO: 取引履歴（transaction_history）の記録は DB 配線時に追加する。
    pub fn apply_guess_delta(&self, user_id: u64, delta: i64) -> Option<(i64, i64)> {
        let key = user_id.to_string();
        let mut guard = self.store.lock().unwrap();
        let mut adapter = JsonBalanceStore { store: &mut guard };
        for _ in 0..UPDATE_ATTEMPTS {
            let old_balance = adapter.read_balance(&key)?;
            let new_balance = (old_balance + delta).max(0);
            if adapter.cas_update(&key, old_balance, new_balance) {
                return Some((new_balance - old_balance, new_balance));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_wallet() -> (LocalWallet, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-wallet-test-{}-{n}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        (LocalWallet::new(path.clone()), path)
    }

    #[test]
    fn change_balance_requires_existing_row_unless_create_with() {
        let (wallet, path) = temp_wallet();
        // 行が無いユーザーへの加算は Python 版どおり失敗する。
        assert_eq!(wallet.change_balance(1, 100, false), ChangeOutcome::Failed);
        assert_eq!(
            wallet.change_balance(1, -100, true),
            ChangeOutcome::Insufficient
        );
        // create_with で作ってから加算できる。
        assert_eq!(
            wallet.change_balance_with(1, 100, false, Some(1000)),
            ChangeOutcome::Updated(1100)
        );
        assert_eq!(wallet.balance(1), Some(1100));
        // require_funds: 残高不足は Insufficient、ちょうど全額は通る。
        assert_eq!(
            wallet.change_balance(1, -1101, true),
            ChangeOutcome::Insufficient
        );
        assert_eq!(
            wallet.change_balance(1, -1100, true),
            ChangeOutcome::Updated(0)
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn balances_persist_across_reopen() {
        let (wallet, path) = temp_wallet();
        assert_eq!(wallet.get_or_create_balance(7), 0);
        assert_eq!(
            wallet.change_balance(7, 250, false),
            ChangeOutcome::Updated(250)
        );
        drop(wallet);
        let reopened = LocalWallet::new(path.clone());
        assert_eq!(reopened.balance(7), Some(250));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn guess_delta_clamps_at_zero() {
        let (wallet, path) = temp_wallet();
        // 行が無い場合は None（このゲームは無効になる）。
        assert_eq!(wallet.apply_guess_delta(9, 100), None);
        assert_eq!(wallet.get_or_create_balance(9), 0);
        assert_eq!(
            wallet.change_balance(9, 100, false),
            ChangeOutcome::Updated(100)
        );
        // 勝ち: そのまま増える。
        assert_eq!(wallet.apply_guess_delta(9, 280), Some((280, 380)));
        // 負け: 残高を超える分は 0 で止まる（実際の増減が返る）。
        assert_eq!(wallet.apply_guess_delta(9, -1000), Some((-380, 0)));
        let _ = std::fs::remove_file(path);
    }
}
