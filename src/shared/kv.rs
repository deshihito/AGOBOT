//! bot_kv 相当の KV ストア（自前API のテーブル `bot_kv`、使えなければ
//! ローカルの JSON ファイル）。
//! 元: core/support/storage.py（KVStore）
//!
//! Python 版の意味論をそのまま移す:
//! - 本命は遠隔（KvBackend）。未設定・テーブル無し・通信エラー時は
//!   ローカル JSON ファイルに切り替える（落ちない）。
//! - ローカルファイルには常に同じ内容を書いておく（控え）。形式は
//!   `json.dump(indent=2, sort_keys=True, ensure_ascii=False)` で、
//!   namespace ごとのセクション＋未送信ジャーナル `__pending__` を
//!   同じファイルに合本する（実物の出力で互換を検証済み）。
//! - まだ遠隔へ送れていない変更は `__pending__` に残し、再起動後も
//!   古い遠隔値で上書きしない。同じキーへの set/delete は順序どおり送る。
//! - remote_only: ローカル写しもジャーナルも持たず遠隔だけを読み書き
//!   する（失敗は Err で返す）。高頻度な名前空間用。
//!
//! 既知の差分（async → 同期への移植に伴うもの）:
//! - Python 版は asyncio のバックグラウンド再送（指数バックオフ
//!   5秒→最大60秒）とキー別ロックで送信を進める。Rust 版はバック
//!   グラウンド再送を持たず、`flush()` と次回の set/delete/load が
//!   再送の機会になる。送信順序とジャーナルの意味論は同一。
//! - `set`/`delete` は Python 版の wait=True（その場で送信を試みる）
//!   相当。wait=False 相当は `set_deferred`/`delete_deferred`
//!   （記録とローカル写しまでで、送信は flush に任せる）。
//! - テーブル欠落の判定は logic 層の is_missing_table を使う。Python 版は
//!   例外の code/message/str を連結して判定するため、バックエンドは
//!   エラー文字列にコード（PGRST205 等）を含めること。
//! - 書き込み成功後に未送信分を取り除く条件は、Python 版は同一性
//!   （`is`）で判定するが、Rust 版は値の等価で判定する。新しい値が
//!   送信済みの値と等しければ結果は同じになる。

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::logic::support::common::{parse_json, Json};
use crate::logic::support::storage::{
    is_missing_table, load_local_section, load_pending, persist_pending, py_json_eq,
    record_pending, value_matches, PendingEntry, DEFAULT_PATH,
};
use crate::shared::json_store::dump_pretty_sorted;

pub use crate::logic::support::storage::{
    FLUSH_TIMEOUT, MAX_RETRY_DELAY, PAGE_SIZE, REMOTE_TIMEOUT, RETRY_DELAY, TABLE,
};

/// KV ストアのエラー。Python 版の例外に相当し、文字列に判別用の
/// コード（PGRST205 等）を含められる。
#[derive(Debug, Clone, PartialEq)]
pub struct KvError {
    pub message: String,
}

impl KvError {
    pub fn new(message: impl Into<String>) -> Self {
        KvError {
            message: message.into(),
        }
    }
}

impl fmt::Display for KvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for KvError {}

/// 遠隔（自前API の bot_kv テーブル）の抽象。Python 版クライアントの
/// table(TABLE).select/upsert/delete に相当する操作だけを要求する。
/// ページング（PAGE_SIZE=1000 ずつの range 取得）はバックエンド側の
/// 責務で、このトレイトからは見えない。
pub trait KvBackend: Send + Sync {
    /// namespace の全行を読む（{key: value}）。
    fn fetch_all(&self, namespace: &str) -> Result<BTreeMap<String, Json>, KvError>;
    /// 1行だけを読む。行が無ければ None。
    fn fetch_one(&self, namespace: &str, key: &str) -> Result<Option<Json>, KvError>;
    /// 行を upsert する（on_conflict="namespace,key"）。
    fn upsert(&self, namespace: &str, key: &str, value: &Json) -> Result<(), KvError>;
    /// 行を削除する。
    fn delete(&self, namespace: &str, key: &str) -> Result<(), KvError>;
    /// 値が match の全キー・値を含む行だけを読む。既定は全件取得して
    /// 手元で絞る（Python 版の通常ストアと同じ）。サーバー側で
    /// jsonb contains できるバックエンドは上書きしてよい。
    fn fetch_matching(
        &self,
        namespace: &str,
        match_: &[(String, Json)],
    ) -> Result<BTreeMap<String, Json>, KvError> {
        Ok(self
            .fetch_all(namespace)?
            .into_iter()
            .filter(|(_, value)| value_matches(value, match_))
            .collect())
    }
}

/// インメモリの KvBackend。テストと、遠隔が無い環境での差し替え用。
#[derive(Debug, Default)]
pub struct MemoryBackend {
    rows: Mutex<BTreeMap<(String, String), Json>>,
}

impl MemoryBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KvBackend for MemoryBackend {
    fn fetch_all(&self, namespace: &str) -> Result<BTreeMap<String, Json>, KvError> {
        let rows = lock(&self.rows);
        Ok(rows
            .iter()
            .filter(|((ns, _), _)| ns == namespace)
            .map(|((_, key), value)| (key.clone(), value.clone()))
            .collect())
    }

    fn fetch_one(&self, namespace: &str, key: &str) -> Result<Option<Json>, KvError> {
        let rows = lock(&self.rows);
        Ok(rows.get(&(namespace.to_string(), key.to_string())).cloned())
    }

    fn upsert(&self, namespace: &str, key: &str, value: &Json) -> Result<(), KvError> {
        lock(&self.rows).insert((namespace.to_string(), key.to_string()), value.clone());
        Ok(())
    }

    fn delete(&self, namespace: &str, key: &str) -> Result<(), KvError> {
        lock(&self.rows).remove(&(namespace.to_string(), key.to_string()));
        Ok(())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// パスごとのファイルロック（Python 版 _file_locks / _lock_for）。
fn lock_for(path: &Path) -> Arc<Mutex<()>> {
    static REGISTRY: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let registry = REGISTRY.get_or_init(|| Mutex::new(HashMap::new()));
    lock(registry)
        .entry(abs)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

/// KvStore の生成オプション（Python 版 KVStore のキーワード引数）。
#[derive(Clone, Default)]
pub struct KvOptions {
    /// 遠隔クライアント。None なら既定の遠隔（env で BOT 自前 API が
    /// 設定されていればそのバックエンド、未設定ならローカル専用）に
    /// 倒れる。Python 版で client 未指定時に config.db_api を使う
    /// ことに相当する。
    pub backend: Option<Arc<dyn KvBackend>>,
    /// ローカルファイルのパス。None なら環境変数 BOT_KV_FILE、
    /// それも無ければ DEFAULT_PATH（bot_kv.json）。
    pub path: Option<PathBuf>,
    /// ローカル写しを持たず遠隔だけを使う。
    pub remote_only: bool,
}

/// bot_kv の KV ストア。Python 版 KVStore の同期移植。
pub struct KvStore {
    namespace: String,
    backend: Option<Arc<dyn KvBackend>>,
    path: PathBuf,
    remote_only: bool,
    remote_disabled: bool,
    remote_down: bool,
    pending: Vec<(String, PendingEntry)>,
    local_versions: HashMap<String, u64>,
}

/// 既定の遠隔バックエンド（差し替え層）。env（BOT_API_BASE_URL /
/// BOT_API_KEY）が設定されていれば BOT 自前 API の bot_kv テーブルを
/// 使い、未設定なら None（ローカル専用）になる。Python 版で
/// KVStore の client 既定値が config.db_api だったことに相当し、
/// 初回に一度だけ解決して使い回す。
fn default_backend() -> Option<Arc<dyn KvBackend>> {
    static BACKEND: OnceLock<Option<Arc<dyn KvBackend>>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            crate::shared::bot_api::shared_client().map(|client| {
                Arc::new(crate::shared::bot_api::BotApiKvBackend::new(client)) as Arc<dyn KvBackend>
            })
        })
        .clone()
}

impl KvStore {
    /// Python 版の既定生成（クライアントは config.db_api、パスは
    /// 環境変数 BOT_KV_FILE か bot_kv.json）。遠隔は env が設定されて
    /// いれば [`default_backend`] 経由で BOT 自前 API につながり、
    /// 未設定ならローカル専用になる。
    pub fn new(namespace: &str) -> Self {
        Self::with_options(namespace, KvOptions::default())
    }

    pub fn with_options(namespace: &str, options: KvOptions) -> Self {
        let path = options
            .path
            .unwrap_or_else(|| match std::env::var("BOT_KV_FILE") {
                Ok(value) if !value.is_empty() => PathBuf::from(value),
                _ => PathBuf::from(DEFAULT_PATH),
            });
        // backend が明示されなければ既定の遠隔（env 次第）に倒す。
        // 明示された backend（テストの MemoryBackend 等）はそのまま使う。
        let backend = options.backend.or_else(default_backend);
        let mut store = KvStore {
            namespace: namespace.to_string(),
            backend,
            path,
            remote_only: options.remote_only,
            remote_disabled: false,
            remote_down: false,
            pending: Vec::new(),
            local_versions: HashMap::new(),
        };
        if !store.remote_only {
            store.pending = store.load_pending_from_file();
        }
        store
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 自前API が使えるか（クライアントがあり、テーブル欠落で
    /// 無効化されていない）。
    pub fn remote_enabled(&self) -> bool {
        self.backend.is_some() && !self.remote_disabled
    }

    /// 自前API にまだ送れていない変更があるか。
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    // ------------------------------------------------------------ 状態遷移
    fn remote_failed(&mut self, action: &str, error: &KvError) {
        if is_missing_table("", "", &error.message) {
            self.remote_disabled = true;
        }
        if !self.remote_down {
            self.remote_down = true;
            tracing::warn!(
                "自前API の {} を {} できませんでした。ローカルのファイル（{}）を使います{}: {}",
                TABLE,
                action,
                self.path.display(),
                if self.remote_disabled {
                    "（テーブルがありません。docs/sql/bot_kv.sql を実行してください）"
                } else {
                    ""
                },
                error.message
            );
        } else {
            tracing::debug!(
                "自前API の {} を {} できませんでした: {}",
                TABLE,
                action,
                error.message
            );
        }
    }

    fn remote_recovered(&mut self, action: &str) {
        if self.remote_down {
            self.remote_down = false;
            tracing::info!("自前API の {} への接続が復旧しました（{}）", TABLE, action);
        }
    }

    // ------------------------------------------------------------ ローカルファイル
    /// ファイル全体を読む（KVStore._read_file）。読めない・dict でない
    /// 場合は空の dict。
    fn read_file(&self) -> Json {
        let data = std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| parse_json(&text));
        match data {
            Some(value @ Json::Obj(_)) => value,
            Some(_) => Json::Obj(Vec::new()),
            None => Json::Obj(Vec::new()),
        }
    }

    /// ファイル全体を書く（KVStore._write_file）。同じフォルダの一時
    /// ファイル（接頭辞 .bot_kv_ / 接尾辞 .json）へ書いて replace する。
    /// 失敗はログに残して握りつぶす（Python 版と同じ）。
    fn write_file(&self, data: &Json) {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let abs = if self.path.is_absolute() {
            self.path.clone()
        } else {
            std::env::current_dir().unwrap_or_default().join(&self.path)
        };
        let folder = abs.parent().map(Path::to_path_buf).unwrap_or_default();
        let tmp = folder.join(format!(
            ".bot_kv_{}_{}.json",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let result = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(dump_pretty_sorted(data).as_bytes())?;
            drop(file);
            std::fs::rename(&tmp, &abs)
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&tmp);
            tracing::error!(
                "保存ファイルに書けませんでした: {}: {}",
                self.path.display(),
                error
            );
        }
    }

    /// ローカル写しから自 namespace のセクションを読む（load_local）。
    pub fn load_local(&self) -> BTreeMap<String, Json> {
        let file_lock = lock_for(&self.path);
        let _guard = lock(&file_lock);
        load_local_section(&self.read_file(), &self.namespace)
            .into_iter()
            .collect()
    }

    /// ローカル写しのセクションをロック内で読み→変更→書きする
    /// （_update_local）。セクションが空になれば namespace のキー
    /// 自体を取り除く。
    fn update_local(&self, change: impl FnOnce(&mut BTreeMap<String, Json>)) {
        let file_lock = lock_for(&self.path);
        let _guard = lock(&file_lock);
        let mut data = self.read_file();
        let mut section: BTreeMap<String, Json> = load_local_section(&data, &self.namespace)
            .into_iter()
            .collect();
        change(&mut section);
        let Json::Obj(top) = &mut data else {
            return;
        };
        if section.is_empty() {
            top.retain(|(k, _)| k != &self.namespace);
        } else {
            let value = Json::Obj(section.into_iter().collect());
            if let Some(slot) = top.iter_mut().find(|(k, _)| k == &self.namespace) {
                slot.1 = value;
            } else {
                top.push((self.namespace.clone(), value));
            }
        }
        self.write_file(&data);
    }

    fn load_pending_from_file(&self) -> Vec<(String, PendingEntry)> {
        let file_lock = lock_for(&self.path);
        let _guard = lock(&file_lock);
        load_pending(&self.read_file(), &self.namespace)
    }

    /// 未送信ジャーナルをファイルへ書き戻す（_persist_pending）。
    fn persist_pending(&self) {
        let file_lock = lock_for(&self.path);
        let _guard = lock(&file_lock);
        let mut data = self.read_file();
        persist_pending(&mut data, &self.namespace, &self.pending);
        self.write_file(&data);
    }

    fn bump(&mut self, key: &str) {
        *self.local_versions.entry(key.to_string()).or_insert(0) += 1;
    }

    // ------------------------------------------------------------ 送信
    /// このキーの未送信値を、いまの最新の内容で書き込む。成功したら
    /// true（KVStore._write_key）。書いている間に新しい値が来たら、
    /// その値を続けて書く（古い値で終わらせない）。
    fn write_key(&mut self, key: &str) -> bool {
        loop {
            let Some((_, entry)) = self.pending.iter().find(|(k, _)| k == key) else {
                return true;
            };
            let entry = entry.clone();
            if !self.remote_enabled() {
                return false;
            }
            let backend = self.backend.clone().expect("remote_enabled");
            let (action, result) = match &entry {
                PendingEntry::Deleted => ("削除", backend.delete(&self.namespace, key)),
                PendingEntry::Value(value) => ("保存", backend.upsert(&self.namespace, key, value)),
            };
            if let Err(error) = result {
                self.remote_failed(action, &error);
                return false;
            }
            let unchanged = self
                .pending
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, current)| *current == entry)
                .unwrap_or(false);
            if unchanged {
                self.pending.retain(|(k, _)| k != key);
                self.persist_pending();
                self.remote_recovered(action);
                return true;
            }
        }
    }

    /// 未送信の変更を今すぐ送る。全部送れたら true（KVStore.flush）。
    pub fn flush(&mut self) -> bool {
        if self.pending.is_empty() {
            return true;
        }
        if !self.remote_enabled() {
            return false;
        }
        let keys: Vec<String> = self.pending.iter().map(|(k, _)| k.clone()).collect();
        let mut all_ok = true;
        for key in keys {
            if !self.write_key(&key) {
                all_ok = false;
            }
        }
        self.pending.is_empty() && all_ok
    }

    // ------------------------------------------------------------ 読み書き
    fn require_remote(&self) -> Result<Arc<dyn KvBackend>, KvError> {
        if self.remote_enabled() {
            Ok(self.backend.clone().expect("remote_enabled"))
        } else {
            Err(KvError::new("remote_only の KVStore は自前APIが使えません"))
        }
    }

    fn load_remote_only(
        &mut self,
        match_: Option<&[(String, Json)]>,
    ) -> Result<BTreeMap<String, Json>, KvError> {
        let backend = self.require_remote()?;
        let result = match match_ {
            Some(m) => backend.fetch_matching(&self.namespace, m),
            None => backend.fetch_all(&self.namespace),
        };
        match result {
            Ok(values) => {
                self.remote_recovered("読み込み");
                Ok(values)
            }
            Err(error) => {
                self.remote_failed("読み込み", &error);
                Err(error)
            }
        }
    }

    /// この namespace の全データ。未送信のローカル変更があればそちらを
    /// 優先する（KVStore.load_all）。
    pub fn load_all(&mut self) -> Result<BTreeMap<String, Json>, KvError> {
        if self.remote_only {
            return self.load_remote_only(None);
        }
        if self.remote_enabled() {
            let snapshot = self.pending.clone();
            let versions = self.local_versions.clone();
            let backend = self.backend.clone().expect("remote_enabled");
            match backend.fetch_all(&self.namespace) {
                Ok(result) => {
                    let mut merged = result;
                    // 読んでいる間に送信が終わったキーも、スナップショット
                    // 側の値が最新。
                    for pending in [snapshot, self.pending.clone()] {
                        for (key, entry) in &pending {
                            match entry {
                                PendingEntry::Deleted => {
                                    merged.remove(key);
                                }
                                PendingEntry::Value(value) => {
                                    merged.insert(key.clone(), value.clone());
                                }
                            }
                        }
                    }
                    // 読んでいる間に保存されたキーは、いまのローカルの
                    // 値が最新。
                    let local_now = self.load_local();
                    for (key, version) in &self.local_versions.clone() {
                        if versions.get(key) == Some(version) {
                            continue;
                        }
                        match local_now.get(key) {
                            Some(value) => {
                                merged.insert(key.clone(), value.clone());
                            }
                            None => {
                                merged.remove(key);
                            }
                        }
                    }
                    // ローカルの写しと同一なら書き直さない。
                    if !maps_eq(&merged, &local_now) {
                        self.update_local(|section| *section = merged.clone());
                    }
                    self.remote_recovered("読み込み");
                    return Ok(merged);
                }
                Err(error) => self.remote_failed("読み込み", &error),
            }
        }
        Ok(self.load_local())
    }

    /// 値が match の全キー・値を含むレコードだけを読む
    /// （KVStore.load_matching）。
    pub fn load_matching(
        &mut self,
        match_: &[(String, Json)],
    ) -> Result<BTreeMap<String, Json>, KvError> {
        if self.remote_only {
            return self.load_remote_only(Some(match_));
        }
        let records = self.load_all()?;
        Ok(records
            .into_iter()
            .filter(|(_, value)| value_matches(value, match_))
            .collect())
    }

    /// 1キーだけを保存先から読み直す。キーが無ければ None
    /// （KVStore.load_one）。優先順位は load_all と同じ。
    pub fn load_one(&mut self, key: &str) -> Result<Option<Json>, KvError> {
        if self.remote_only {
            let backend = self.require_remote()?;
            return match backend.fetch_one(&self.namespace, key) {
                Ok(value) => {
                    self.remote_recovered("読み込み");
                    Ok(value)
                }
                Err(error) => {
                    self.remote_failed("読み込み", &error);
                    Err(error)
                }
            };
        }
        if self.remote_enabled() {
            let snapshot = self
                .pending
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, entry)| entry.clone());
            let version = self.local_versions.get(key).copied().unwrap_or(0);
            let backend = self.backend.clone().expect("remote_enabled");
            match backend.fetch_one(&self.namespace, key) {
                Ok(remote_value) => {
                    self.remote_recovered("読み込み");
                    let mut found = remote_value.is_some();
                    let mut value = remote_value;
                    for entry in [snapshot, self.pending_entry(key)] {
                        let Some(entry) = entry else { continue };
                        match entry {
                            PendingEntry::Deleted => {
                                found = false;
                                value = None;
                            }
                            PendingEntry::Value(v) => {
                                found = true;
                                value = Some(v);
                            }
                        }
                    }
                    if self.local_versions.get(key).copied().unwrap_or(0) != version {
                        let local_now = self.load_local();
                        match local_now.get(key) {
                            Some(v) => {
                                found = true;
                                value = Some(v.clone());
                            }
                            None => {
                                found = false;
                                value = None;
                            }
                        }
                    }
                    return Ok(if found { value } else { None });
                }
                Err(error) => self.remote_failed("読み込み", &error),
            }
        }
        Ok(self.load_local().get(key).cloned())
    }

    fn pending_entry(&self, key: &str) -> Option<PendingEntry> {
        self.pending
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, entry)| entry.clone())
    }

    /// 値を保存する（KVStore.set の wait=True 相当）。
    pub fn set(&mut self, key: &str, value: Json) -> Result<(), KvError> {
        self.set_inner(key, PendingEntry::Value(value), true)
    }

    /// KVStore.set の wait=False 相当。記録とローカル写しまで行い、
    /// 送信は flush() に任せる。
    pub fn set_deferred(&mut self, key: &str, value: Json) -> Result<(), KvError> {
        self.set_inner(key, PendingEntry::Value(value), false)
    }

    /// キーを削除する（KVStore.delete の wait=True 相当）。
    pub fn delete(&mut self, key: &str) -> Result<(), KvError> {
        self.set_inner(key, PendingEntry::Deleted, true)
    }

    /// KVStore.delete の wait=False 相当。
    pub fn delete_deferred(&mut self, key: &str) -> Result<(), KvError> {
        self.set_inner(key, PendingEntry::Deleted, false)
    }

    fn set_inner(&mut self, key: &str, entry: PendingEntry, wait: bool) -> Result<(), KvError> {
        if self.remote_only {
            let backend = self.require_remote()?;
            let (action, result) = match &entry {
                PendingEntry::Deleted => ("削除", backend.delete(&self.namespace, key)),
                PendingEntry::Value(value) => ("保存", backend.upsert(&self.namespace, key, value)),
            };
            return match result {
                Ok(()) => {
                    self.remote_recovered(action);
                    Ok(())
                }
                Err(error) => {
                    self.remote_failed(action, &error);
                    Err(error)
                }
            };
        }
        self.bump(key);
        let recorded = record_pending(
            &mut self.pending,
            self.backend.is_some(),
            key,
            entry.clone(),
        );
        // ジャーナルの永続化とローカル写しの更新を 1 回のファイル処理に
        // まとめる（Python 版 _write_local_state と同じ順序）。
        if recorded {
            self.persist_pending();
        }
        match &entry {
            PendingEntry::Deleted => {
                self.update_local(|section| {
                    section.remove(key);
                });
            }
            PendingEntry::Value(value) => {
                let value = value.clone();
                self.update_local(|section| {
                    section.insert(key.to_string(), value);
                });
            }
        }
        if !self.remote_enabled() {
            return Ok(());
        }
        if wait {
            self.write_key(key);
        }
        Ok(())
    }
}

/// 2つの {key: value} が Python の dict == で等しいか。
fn maps_eq(a: &BTreeMap<String, Json>, b: &BTreeMap<String, Json>) -> bool {
    let to_obj = |m: &BTreeMap<String, Json>| {
        Json::Obj(m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
    };
    py_json_eq(&to_obj(a), &to_obj(b))
}

/// 未送信の変更を、渡された全ストアから送る（KVStore 用の
/// flush_all）。終了前に呼ぶ。
pub fn flush_all(stores: &mut [&mut KvStore]) -> bool {
    stores.iter_mut().all(|store| store.flush())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn temp_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "agobot_kv_{}_{}_{}",
            std::process::id(),
            tag,
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 失敗を切り替えられるテスト用バックエンド。
    struct FlakyBackend {
        inner: MemoryBackend,
        fail: AtomicBool,
        error: String,
    }

    impl FlakyBackend {
        fn new() -> Self {
            FlakyBackend {
                inner: MemoryBackend::new(),
                fail: AtomicBool::new(false),
                error: "boom connection failed".to_string(),
            }
        }
        fn check(&self) -> Result<(), KvError> {
            if self.fail.load(Ordering::SeqCst) {
                Err(KvError::new(self.error.clone()))
            } else {
                Ok(())
            }
        }
    }

    impl KvBackend for FlakyBackend {
        fn fetch_all(&self, namespace: &str) -> Result<BTreeMap<String, Json>, KvError> {
            self.check()?;
            self.inner.fetch_all(namespace)
        }
        fn fetch_one(&self, namespace: &str, key: &str) -> Result<Option<Json>, KvError> {
            self.check()?;
            self.inner.fetch_one(namespace, key)
        }
        fn upsert(&self, namespace: &str, key: &str, value: &Json) -> Result<(), KvError> {
            self.check()?;
            self.inner.upsert(namespace, key, value)
        }
        fn delete(&self, namespace: &str, key: &str) -> Result<(), KvError> {
            self.check()?;
            self.inner.delete(namespace, key)
        }
    }

    #[test]
    fn local_only_file_matches_python_output() {
        // Python 実物（storage.py, client=None）が出力したバイト列と
        // 完全一致すること（互換の担保）。
        let dir = temp_dir("oracle");
        let path = dir.join("bot_kv.json");
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        store.set("123", obj(vec![("a", Json::Int(1))])).unwrap();
        store
            .set(
                "ユーザー",
                Json::Arr(vec![
                    Json::Int(1),
                    Json::Num(2.5),
                    Json::Str("x\ny".to_string()),
                ]),
            )
            .unwrap();
        store.set("zzz", Json::Bool(true)).unwrap();
        let expected = concat!(
            "{\n",
            "  \"muted\": {\n",
            "    \"123\": {\n",
            "      \"a\": 1\n",
            "    },\n",
            "    \"zzz\": true,\n",
            "    \"ユーザー\": [\n",
            "      1,\n",
            "      2.5,\n",
            "      \"x\\ny\"\n",
            "    ]\n",
            "  }\n",
            "}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
        // client=None のときはジャーナルを作らない（Python 版と同じ）。
        assert!(!store.has_pending());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reads_python_written_pending_file() {
        // Python 実物（接続失敗クライアント）が出力したファイルを読む。
        let dir = temp_dir("pyfile");
        let path = dir.join("bot_kv.json");
        let python_output = concat!(
            "{\n",
            "  \"__pending__\": {\n",
            "    \"muted\": {\n",
            "      \"123\": {\n",
            "        \"value\": {\n",
            "          \"a\": 1\n",
            "        }\n",
            "      },\n",
            "      \"999\": {\n",
            "        \"deleted\": true\n",
            "      }\n",
            "    }\n",
            "  },\n",
            "  \"muted\": {\n",
            "    \"123\": {\n",
            "      \"a\": 1\n",
            "    }\n",
            "  }\n",
            "}"
        );
        std::fs::write(&path, python_output).unwrap();
        let backend = Arc::new(FlakyBackend::new());
        backend.fail.store(true, Ordering::SeqCst);
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend),
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        // 再起動後も未送信ジャーナルが残っている。
        assert!(store.has_pending());
        // 遠隔が落ちていればローカル写しを返す（未送信の削除も反映）。
        let all = store.load_all().unwrap();
        assert_eq!(all.get("123"), Some(&obj(vec![("a", Json::Int(1))])));
        assert!(!all.contains_key("999"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pending_flushes_after_remote_recovers() {
        let dir = temp_dir("recover");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(FlakyBackend::new());
        backend.fail.store(true, Ordering::SeqCst);
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend.clone()),
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        store.set("123", obj(vec![("a", Json::Int(1))])).unwrap();
        assert!(store.has_pending());
        // ファイルに __pending__ が残っている。
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(crate::logic::support::storage::PENDING_SECTION));
        // 復旧後に flush すると遠隔へ届き、ジャーナルが消える。
        backend.fail.store(false, Ordering::SeqCst);
        assert!(store.flush());
        assert!(!store.has_pending());
        assert_eq!(
            backend.inner.fetch_one("muted", "123").unwrap(),
            Some(obj(vec![("a", Json::Int(1))]))
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(crate::logic::support::storage::PENDING_SECTION));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn remote_value_and_pending_priority_on_load_all() {
        let dir = temp_dir("merge");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(FlakyBackend::new());
        backend
            .inner
            .upsert("muted", "old", &Json::Str("remote".to_string()))
            .unwrap();
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend.clone()),
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        // 遠隔の値が読め、ローカル写しにも反映される。
        let all = store.load_all().unwrap();
        assert_eq!(all.get("old"), Some(&Json::Str("remote".to_string())));
        assert_eq!(
            store.load_local().get("old"),
            Some(&Json::Str("remote".to_string()))
        );
        // 未送信の新しい値が遠隔の古い値より優先される。
        backend.fail.store(true, Ordering::SeqCst);
        store.set("old", Json::Str("newer".to_string())).unwrap();
        backend.fail.store(false, Ordering::SeqCst);
        // 遠隔にはまだ古い値があるが、未送信分が勝つ。
        let all = store.load_all().unwrap();
        assert_eq!(all.get("old"), Some(&Json::Str("newer".to_string())));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn delete_removes_local_and_remote() {
        let dir = temp_dir("delete");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(MemoryBackend::new());
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend.clone()),
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        store.set("k", Json::Int(7)).unwrap();
        assert_eq!(backend.fetch_one("muted", "k").unwrap(), Some(Json::Int(7)));
        store.delete("k").unwrap();
        assert_eq!(backend.fetch_one("muted", "k").unwrap(), None);
        assert_eq!(store.load_one("k").unwrap(), None);
        assert!(!store.has_pending());
        // namespace が空になればファイルからセクションが消える。
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "{}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn remote_only_bypasses_local_file() {
        let dir = temp_dir("remoteonly");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(MemoryBackend::new());
        let mut store = KvStore::with_options(
            "wallet",
            KvOptions {
                backend: Some(backend.clone()),
                path: Some(path.clone()),
                remote_only: true,
            },
        );
        store.set("u1", Json::Int(100)).unwrap();
        assert_eq!(store.load_one("u1").unwrap(), Some(Json::Int(100)));
        assert!(!path.exists());
        // バックエンドが無い remote_only は Err（Python 版 RuntimeError）。
        let mut no_backend = KvStore::with_options(
            "wallet",
            KvOptions {
                path: Some(path.clone()),
                remote_only: true,
                ..Default::default()
            },
        );
        assert!(no_backend.set("u1", Json::Int(1)).is_err());
        assert!(no_backend.load_all().is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_table_disables_remote() {
        let dir = temp_dir("notable");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(FlakyBackend {
            inner: MemoryBackend::new(),
            fail: AtomicBool::new(true),
            error: "PGRST205: Could not find the table".to_string(),
        });
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend),
                path: Some(path),
                ..Default::default()
            },
        );
        assert!(store.remote_enabled());
        store.set("k", Json::Int(1)).unwrap();
        // テーブル欠落を検出したら再起動まで遠隔を使わない。
        assert!(!store.remote_enabled());
        assert!(store.has_pending());
        assert!(!store.flush());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_matching_filters_by_value() {
        let dir = temp_dir("matching");
        let path = dir.join("bot_kv.json");
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                path: Some(path),
                ..Default::default()
            },
        );
        store
            .set(
                "1",
                obj(vec![("guild", Json::Int(10)), ("on", Json::Bool(true))]),
            )
            .unwrap();
        store
            .set(
                "2",
                obj(vec![("guild", Json::Int(20)), ("on", Json::Bool(true))]),
            )
            .unwrap();
        let matched = store
            .load_matching(&[("guild".to_string(), Json::Int(10))])
            .unwrap();
        assert_eq!(matched.len(), 1);
        assert!(matched.contains_key("1"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn namespaces_share_one_file() {
        let dir = temp_dir("shared");
        let path = dir.join("bot_kv.json");
        let mut a = KvStore::with_options(
            "a_ns",
            KvOptions {
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        let mut b = KvStore::with_options(
            "b_ns",
            KvOptions {
                path: Some(path.clone()),
                ..Default::default()
            },
        );
        a.set("k", Json::Int(1)).unwrap();
        b.set("k", Json::Int(2)).unwrap();
        assert_eq!(a.load_all().unwrap().get("k"), Some(&Json::Int(1)));
        assert_eq!(b.load_all().unwrap().get("k"), Some(&Json::Int(2)));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn flush_all_reports_pending_failure() {
        let dir = temp_dir("flushall");
        let path = dir.join("bot_kv.json");
        let backend = Arc::new(FlakyBackend::new());
        backend.fail.store(true, Ordering::SeqCst);
        let mut store = KvStore::with_options(
            "muted",
            KvOptions {
                backend: Some(backend),
                path: Some(path),
                ..Default::default()
            },
        );
        store.set("k", Json::Int(1)).unwrap();
        assert!(!flush_all(&mut [&mut store]));
        std::fs::remove_dir_all(&dir).ok();
    }
}
