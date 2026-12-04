//! 配線層の残高ストア（実 DB バックエンドへの差し替え層）。
//! 元: core/general/wallet/cog.py の WalletCog._change_balance と
//! core/game/guess/cog.py の残高読み書き（config.db_api の users テーブル）。
//!
//! バックエンドは env で切り替わる:
//! - BOT_API_BASE_URL / BOT_API_KEY が設定されていれば遠隔が正になる
//!   （BOT 自前 API 経由の users テーブル＋CAS。shared::bot_api）。
//! - 未設定ならローカル台帳（shared の JsonStore、
//!   data/wallet_local.json）で代替する。
//!
//! 計算規則（CAS リトライ・残高不足の判定）はどちらのバックエンドでも
//! logic 側（logic::general::wallet::change_balance /
//! logic::game::guess）を使い、このファイルは BalanceStore トレイトの
//! 実保存先だけを担う。呼び出し側は [`Wallet`] のメソッドだけを見る。
//!
//! 移行手順: 遠隔へ切り替えるとき、data/wallet_local.json の既存残高は
//! 自動移行されない。Python 版 BOT を止めた状態でローカル残高を
//! users テーブルへ投入してから env を設定すること。env を外すと
//! 古いローカル残高に戻って見えるため、切り替えは一方向として扱う
//! （詳細は shared::bot_api の移行手順）。
//!
//! 既知の差分:
//! - 遠隔の読み書きエラーは BalanceStore に伝播経路が無いため
//!   「行なし／CAS 失敗」に倒れ、リトライの末 Failed になる
//!   （Python 版は例外が cog まで伝わる）。
//! - guess の _get_profile は行作成時に max_box_slots=20 も入れる。
//!   遠隔では Python 版どおり入れるが、ローカル台帳は残高しか
//!   持たないため入れない。
//! - guess の取引履歴（transaction_history への insert）は DB 依存の
//!   ため未実装（ローカル・遠隔とも）。残高反映そのものは
//!   Python 版どおり有効にする。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::logic::game::guess::UPDATE_ATTEMPTS;
use crate::logic::general::wallet::{change_balance, BalanceStore, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::shared::bot_api::{BotApiClient, BotApiFilter};
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// 残高の正のテーブル（Python 版 users テーブル）。
const USERS_TABLE: &str = "users";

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

/// BOT 自前 API（users テーブル）を BalanceStore として使うアダプタ。
/// Python 版 WalletCog._change_balance の実クエリそのもの:
/// select balance → update ... eq(user_id).eq(balance, old) の CAS、
/// 行が無ければ {user_id, balance, debt: 0} を insert する。
struct RemoteBalanceStore<'a> {
    client: &'a BotApiClient,
}

impl RemoteBalanceStore<'_> {
    fn user_filter(user_id: &str) -> BotApiFilter {
        BotApiFilter::eq("user_id", Json::Str(user_id.to_string()))
    }
}

impl BalanceStore for RemoteBalanceStore<'_> {
    fn read_balance(&mut self, user_id: &str) -> Option<i64> {
        let rows = self
            .client
            .select(
                USERS_TABLE,
                Some("balance"),
                vec![Self::user_filter(user_id)],
                Some(1),
                None,
            )
            .ok()?;
        rows.first()
            .and_then(|row| row.get("balance"))
            .and_then(json_i64)
    }

    fn cas_update(&mut self, user_id: &str, old: i64, new: i64) -> bool {
        let values = Json::Obj(vec![("balance".to_string(), Json::Int(new))]);
        let filters = vec![
            Self::user_filter(user_id),
            BotApiFilter::eq("balance", Json::Int(old)),
        ];
        self.client
            .update(USERS_TABLE, values, filters)
            .map(|rows| !rows.is_empty())
            .unwrap_or(false)
    }

    fn insert_user(&mut self, user_id: &str, balance: i64) -> bool {
        let values = Json::Obj(vec![
            ("user_id".to_string(), Json::Str(user_id.to_string())),
            ("balance".to_string(), Json::Int(balance)),
            ("debt".to_string(), Json::Int(0)),
        ]);
        self.client
            .insert(USERS_TABLE, values)
            .map(|rows| !rows.is_empty())
            .unwrap_or(false)
    }
}

/// guess の _apply_delta のループ（ストア共通）。直前に読み直して
/// delta を反映し、残高はマイナスにしない。反映できたら
/// (実際の増減, 新しい残高)。
fn guess_delta(store: &mut dyn BalanceStore, user_id: &str, delta: i64) -> Option<(i64, i64)> {
    for _ in 0..UPDATE_ATTEMPTS {
        let old_balance = store.read_balance(user_id)?;
        let new_balance = (old_balance + delta).max(0);
        if store.cas_update(user_id, old_balance, new_balance) {
            return Some((new_balance - old_balance, new_balance));
        }
    }
    None
}

/// 残高ストアの実体。バックエンドは生成時に決まる
/// （[`Wallet::load_default`] は env で遠隔/ローカルを切り替える）。
pub struct Wallet {
    inner: WalletInner,
}

enum WalletInner {
    /// ローカル台帳。本体は Mutex で守った JsonStore。
    Local(Mutex<JsonStore>),
    /// 遠隔（BOT 自前 API の users テーブル）。
    Remote(Arc<BotApiClient>),
}

/// 互換エイリアス（差し替え層を入れる前の呼び出し側が使う名前）。
/// 実体は [`Wallet`] で、load_default は env 次第で遠隔にもなる。
pub type LocalWallet = Wallet;

impl Wallet {
    /// ローカル台帳を明示して開く。
    pub fn new(path: PathBuf) -> Self {
        // 残高は 1 件ごとに即 flush する（Python 版は DB へ即時反映）。
        let store = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        Self {
            inner: WalletInner::Local(Mutex::new(store)),
        }
    }

    /// 遠隔バックエンドで開く。
    pub fn with_client(client: Arc<BotApiClient>) -> Self {
        Self {
            inner: WalletInner::Remote(client),
        }
    }

    /// 既定の開き方（差し替え層）: BOT 自前 API が env で設定されて
    /// いれば遠隔、無ければ data/wallet_local.json のローカル台帳。
    pub fn load_default() -> Self {
        match crate::shared::bot_api::shared_client() {
            Some(client) => Self::with_client(client),
            None => Self::new(super::data_file("wallet_local.json")),
        }
    }

    /// 遠隔バックエンドで動いているか（起動ログ・テスト用）。
    pub fn is_remote(&self) -> bool {
        matches!(self.inner, WalletInner::Remote(_))
    }

    /// 現在の残高。行が無ければ None。
    pub fn balance(&self, user_id: u64) -> Option<i64> {
        let key = user_id.to_string();
        match &self.inner {
            WalletInner::Local(store) => {
                let mut guard = store.lock().unwrap();
                let mut adapter = JsonBalanceStore { store: &mut guard };
                adapter.read_balance(&key)
            }
            WalletInner::Remote(client) => {
                let mut store = RemoteBalanceStore { client };
                store.read_balance(&key)
            }
        }
    }

    /// 全ユーザーの残高一覧（ランキング用、バッチ BI）。
    /// 遠隔バックエンドでは全件取得の口が無いため空を返す（TODO）。
    pub fn all_balances(&self) -> Vec<(u64, i64)> {
        match &self.inner {
            WalletInner::Local(store) => {
                let guard = store.lock().unwrap();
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
            WalletInner::Remote(_) => Vec::new(),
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
        let key = user_id.to_string();
        match &self.inner {
            WalletInner::Local(store) => {
                let mut guard = store.lock().unwrap();
                let mut adapter = JsonBalanceStore { store: &mut guard };
                change_balance(&mut adapter, &key, delta, require_funds, create_with)
            }
            WalletInner::Remote(client) => {
                let mut store = RemoteBalanceStore { client };
                change_balance(&mut store, &key, delta, require_funds, create_with)
            }
        }
    }

    /// guess の _get_profile 相当: 残高を返し、行が無ければ残高 0 で作る。
    pub fn get_or_create_balance(&self, user_id: u64) -> i64 {
        if let Some(balance) = self.balance(user_id) {
            return balance;
        }
        let key = user_id.to_string();
        match &self.inner {
            WalletInner::Local(store) => {
                let mut guard = store.lock().unwrap();
                let mut adapter = JsonBalanceStore { store: &mut guard };
                if adapter.insert_user(&key, 0) {
                    0
                } else {
                    // 同時に作られていた場合は読み直す。
                    adapter.read_balance(&key).unwrap_or(0)
                }
            }
            WalletInner::Remote(client) => {
                // Python 版 guess は {user_id, balance: 0, max_box_slots: 20}
                // を insert する（wallet 側の insert と列が違う）。
                let values = Json::Obj(vec![
                    ("user_id".to_string(), Json::Str(key.clone())),
                    ("balance".to_string(), Json::Int(0)),
                    ("max_box_slots".to_string(), Json::Int(20)),
                ]);
                if let Ok(rows) = client.insert(USERS_TABLE, values) {
                    if !rows.is_empty() {
                        return 0;
                    }
                }
                // 同時に作られていた場合は読み直す。
                let mut store = RemoteBalanceStore { client };
                store.read_balance(&key).unwrap_or(0)
            }
        }
    }

    /// guess の _apply_delta 相当: 直前に読み直して delta を反映し、
    /// 残高はマイナスにしない。反映できたら (実際の増減, 新しい残高)。
    /// TODO: 取引履歴（transaction_history）の記録は別途追加する。
    pub fn apply_guess_delta(&self, user_id: u64, delta: i64) -> Option<(i64, i64)> {
        let key = user_id.to_string();
        match &self.inner {
            WalletInner::Local(store) => {
                let mut guard = store.lock().unwrap();
                let mut adapter = JsonBalanceStore { store: &mut guard };
                guess_delta(&mut adapter, &key, delta)
            }
            WalletInner::Remote(client) => {
                let mut store = RemoteBalanceStore { client };
                guess_delta(&mut store, &key, delta)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::bot_api::MockBotApiTransport;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_wallet() -> (Wallet, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-wallet-test-{}-{n}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        (Wallet::new(path.clone()), path)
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
        let reopened = Wallet::new(path.clone());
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

    // ---------------------------------------------------- 遠隔バックエンド

    fn remote_wallet(
        responses: Vec<Result<(u16, String), crate::shared::bot_api::BotApiError>>,
    ) -> (Wallet, Arc<MockBotApiTransport>) {
        let transport = Arc::new(MockBotApiTransport::new(responses));
        let client = Arc::new(BotApiClient::with_transport(
            "http://127.0.0.1:18080",
            "test-key",
            Duration::from_secs(10),
            transport.clone(),
        ));
        (Wallet::with_client(client), transport)
    }

    fn ok(body: &str) -> Result<(u16, String), crate::shared::bot_api::BotApiError> {
        MockBotApiTransport::json_response(200, body)
    }

    #[test]
    fn remote_change_balance_creates_row_with_debt_zero() {
        // select で行なし → insert 成功で Updated。
        let (wallet, transport) = remote_wallet(vec![
            ok(r#"{"data": []}"#),
            ok(r#"{"data": [{"user_id": "42", "balance": 1100}]}"#),
        ]);
        assert!(wallet.is_remote());
        assert_eq!(
            wallet.change_balance_with(42, 100, false, Some(1000)),
            ChangeOutcome::Updated(1100)
        );
        let recorded = transport.requests.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        // insert の values は Python 版どおり {user_id, balance, debt: 0}。
        let sent = crate::logic::support::common::parse_json(&recorded[1].body).unwrap();
        assert_eq!(sent.get("action"), Some(&Json::Str("insert".to_string())));
        let values = sent.get("values").unwrap();
        assert_eq!(values.get("user_id"), Some(&Json::Str("42".to_string())));
        assert_eq!(values.get("balance"), Some(&Json::Int(1100)));
        assert_eq!(values.get("debt"), Some(&Json::Int(0)));
    }

    #[test]
    fn remote_change_balance_cas_retries_on_contention() {
        // 1回目: select 500 → update が空（競合）→ 2回目: select 700 → update 成功。
        let (wallet, transport) = remote_wallet(vec![
            ok(r#"{"data": [{"balance": 500}]}"#),
            ok(r#"{"data": []}"#),
            ok(r#"{"data": [{"balance": 700}]}"#),
            ok(r#"{"data": [{"balance": 750}]}"#),
        ]);
        assert_eq!(
            wallet.change_balance(42, 50, false),
            ChangeOutcome::Updated(750)
        );
        let recorded = transport.requests.lock().unwrap();
        assert_eq!(recorded.len(), 4);
        // CAS の update は user_id と旧残高の両方で絞る。
        let sent = crate::logic::support::common::parse_json(&recorded[1].body).unwrap();
        assert_eq!(sent.get("action"), Some(&Json::Str("update".to_string())));
        let filters = sent.get("filters").unwrap();
        let Json::Arr(filters) = filters else {
            panic!("filters は配列のはず");
        };
        assert_eq!(filters.len(), 2);
        assert_eq!(
            filters[1].get("column"),
            Some(&Json::Str("balance".to_string()))
        );
        assert_eq!(filters[1].get("value"), Some(&Json::Int(500)));
    }

    #[test]
    fn remote_require_funds_short_circuits_without_update() {
        let (wallet, transport) = remote_wallet(vec![ok(r#"{"data": [{"balance": 50}]}"#)]);
        assert_eq!(
            wallet.change_balance(42, -100, true),
            ChangeOutcome::Insufficient
        );
        // select 1回だけで、update は送られていない。
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
        // 行が無い＋require_funds は select のみで Insufficient。
        let (wallet, transport) = remote_wallet(vec![ok(r#"{"data": []}"#)]);
        assert_eq!(
            wallet.change_balance(42, -100, true),
            ChangeOutcome::Insufficient
        );
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }

    #[test]
    fn remote_get_or_create_inserts_guess_profile_row() {
        let (wallet, transport) = remote_wallet(vec![
            ok(r#"{"data": []}"#),
            ok(r#"{"data": [{"user_id": "7", "balance": 0}]}"#),
        ]);
        assert_eq!(wallet.get_or_create_balance(7), 0);
        let recorded = transport.requests.lock().unwrap();
        let sent = crate::logic::support::common::parse_json(&recorded[1].body).unwrap();
        let values = sent.get("values").unwrap();
        // guess の _get_profile は max_box_slots=20 を入れる。
        assert_eq!(values.get("max_box_slots"), Some(&Json::Int(20)));
        assert_eq!(values.get("balance"), Some(&Json::Int(0)));
    }

    #[test]
    fn remote_guess_delta_clamps_at_zero() {
        let (wallet, _) = remote_wallet(vec![
            ok(r#"{"data": [{"balance": 100}]}"#),
            ok(r#"{"data": [{"balance": 0}]}"#),
        ]);
        assert_eq!(wallet.apply_guess_delta(9, -1000), Some((-100, 0)));
        // 行が無い場合は None。
        let (wallet, _) = remote_wallet(vec![ok(r#"{"data": []}"#)]);
        assert_eq!(wallet.apply_guess_delta(9, 100), None);
    }

    #[test]
    fn remote_api_error_fails_closed() {
        // API がエラーを返すと読みは「行なし」に倒れ、insert も失敗して
        // 最終的に Failed になる（残高を誤って作らない）。
        let err = || {
            MockBotApiTransport::json_response(
                500,
                r#"{"detail": {"code": "XX", "message": "down"}}"#,
            )
        };
        let (wallet, _) = remote_wallet(vec![err(), err(), err(), err(), err(), err()]);
        assert_eq!(
            wallet.change_balance_with(42, 100, false, Some(1000)),
            ChangeOutcome::Failed
        );
    }
}
