//! support 基盤・運用系（バッチ BG）の配線側の状態。
//! 元: core/support/ 配下の各 Cog がモジュール global や専用ファイルに
//! 保持していた状態（muted の KV・globalchat の登録チャンネル・
//! server_analytics / person_analysis / daily_report / earthquake の
//! 専用 JSON ファイル・command_control のレートカウンタ等）を、
//! Python 版と同じ保存形式のままここへ集約する。
//!
//! 保存形式の対応:
//! - muted: KV namespace `muted`（Python 版 KVStore と同一）。
//! - globalchat 登録チャンネル: `data/global_channels.json`（ID の配列）。
//!   読み込み失敗時は Python 版と同じく上書き保存を止める。
//! - server_analytics: `data/server_analytics.json`
//!   （{"guilds": {gid: {"days": {date: DayData}}}}）。
//! - person_analysis: `data/person_analysis.json`
//!   （{"guilds": {gid: {"started_at", "edges", "hours"}}}）。
//! - daily_report: `data/daily_report.json`（logic の ReportState 形式）。
//! - earthquake 既読: `data/earthquake_feed.json`（{"posted": {...}}）。

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::logic::support::command_control::RateCounter;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::daily_report::{clean_state, ReportState};
use crate::logic::support::earthquake::PostState;
use crate::logic::support::globalchat::RateLimiter as GlobalChatLimiter;
use crate::logic::support::muted::MuteState;
use crate::logic::support::usage_stats::UsageStats;
use crate::shared::json_store::{read_json_file, write_atomic};

use super::EntryStore;

// ---------------------------------------------------------------------
// Json 型の変換（common::Json ⇔ 各 logic モジュールの Json）
// ---------------------------------------------------------------------

/// 各 logic モジュールの Json enum（形は common::Json と同一）へ変換する
/// 関数群を生成する。
macro_rules! json_convert {
    ($to_name:ident, $from_name:ident, $target:path) => {
        pub fn $to_name(value: &CommonJson) -> $target {
            match value {
                CommonJson::Null => <$target>::Null,
                CommonJson::Bool(b) => <$target>::Bool(*b),
                CommonJson::Int(n) => <$target>::Int(*n),
                CommonJson::Num(n) => <$target>::Num(*n),
                CommonJson::Str(s) => <$target>::Str(s.clone()),
                CommonJson::Arr(items) => <$target>::Arr(items.iter().map($to_name).collect()),
                CommonJson::Obj(pairs) => <$target>::Obj(
                    pairs
                        .iter()
                        .map(|(k, v)| (k.clone(), $to_name(v)))
                        .collect(),
                ),
            }
        }

        pub fn $from_name(value: &$target) -> CommonJson {
            use $target as TargetJson;
            match value {
                TargetJson::Null => CommonJson::Null,
                TargetJson::Bool(b) => CommonJson::Bool(*b),
                TargetJson::Int(n) => CommonJson::Int(*n),
                TargetJson::Num(n) => CommonJson::Num(*n),
                TargetJson::Str(s) => CommonJson::Str(s.clone()),
                TargetJson::Arr(items) => CommonJson::Arr(items.iter().map($from_name).collect()),
                TargetJson::Obj(pairs) => CommonJson::Obj(
                    pairs
                        .iter()
                        .map(|(k, v)| (k.clone(), $from_name(v)))
                        .collect(),
                ),
            }
        }
    };
}

json_convert!(to_muted, from_muted, crate::logic::support::muted::Json);
json_convert!(to_ticket, from_ticket, crate::logic::support::ticket::Json);
json_convert!(to_roles, from_roles, crate::logic::support::roles::Json);
json_convert!(to_auth, from_auth, crate::logic::support::auth_panel::Json);
json_convert!(
    to_bot_status,
    from_bot_status,
    crate::logic::support::bot_status::Json
);
json_convert!(
    to_public_ranking,
    from_public_ranking,
    crate::logic::support::public_ranking::Json
);
json_convert!(
    to_daily,
    from_daily,
    crate::logic::support::daily_report::Json
);
json_convert!(to_quest, from_quest, crate::logic::support::quest::Json);
json_convert!(to_sns, from_sns, crate::logic::support::sns::Json);
json_convert!(
    to_bot_control,
    from_bot_control,
    crate::logic::support::common::Json
);
json_convert!(
    to_server_setup,
    from_server_setup,
    crate::logic::support::server_setup::Json
);
/// earthquake の Json は数値が Num のみのため手書きで変換する。
pub fn to_quake(value: &CommonJson) -> crate::logic::support::earthquake::Json {
    use crate::logic::support::earthquake::Json as QuakeJson;
    match value {
        CommonJson::Null => QuakeJson::Null,
        CommonJson::Bool(b) => QuakeJson::Bool(*b),
        CommonJson::Int(n) => QuakeJson::Num(*n as f64),
        CommonJson::Num(n) => QuakeJson::Num(*n),
        CommonJson::Str(s) => QuakeJson::Str(s.clone()),
        CommonJson::Arr(items) => QuakeJson::Arr(items.iter().map(to_quake).collect()),
        CommonJson::Obj(pairs) => QuakeJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_quake(v)))
                .collect(),
        ),
    }
}

/// to_quake の逆変換。
pub fn from_quake(value: &crate::logic::support::earthquake::Json) -> CommonJson {
    use crate::logic::support::earthquake::Json as QuakeJson;
    match value {
        QuakeJson::Null => CommonJson::Null,
        QuakeJson::Bool(b) => CommonJson::Bool(*b),
        QuakeJson::Num(n) => {
            if n.fract() == 0.0 && n.is_finite() {
                CommonJson::Int(*n as i64)
            } else {
                CommonJson::Num(*n)
            }
        }
        QuakeJson::Str(s) => CommonJson::Str(s.clone()),
        QuakeJson::Arr(items) => CommonJson::Arr(items.iter().map(from_quake).collect()),
        QuakeJson::Obj(pairs) => CommonJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), from_quake(v)))
                .collect(),
        ),
    }
}

/// Obj のキーを可変で引く（無ければ None）。
pub fn obj_get_mut<'a>(value: &'a mut CommonJson, key: &str) -> Option<&'a mut CommonJson> {
    if let CommonJson::Obj(pairs) = value {
        pairs.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    } else {
        None
    }
}

/// ai ロジックの Json（同形）から common::Json へ変換する。
/// ai_client::from_serde の戻りを受けるための橋渡し。
pub fn from_ai_json(value: &crate::logic::general::ai::Json) -> CommonJson {
    use crate::logic::general::ai::Json as AiJson;
    match value {
        AiJson::Null => CommonJson::Null,
        AiJson::Bool(b) => CommonJson::Bool(*b),
        AiJson::Int(n) => CommonJson::Int(*n),
        AiJson::Num(n) => CommonJson::Num(*n),
        AiJson::Str(s) => CommonJson::Str(s.clone()),
        AiJson::Arr(items) => CommonJson::Arr(items.iter().map(from_ai_json).collect()),
        AiJson::Obj(pairs) => CommonJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), from_ai_json(v)))
                .collect(),
        ),
    }
}

/// common::Json を JSON テキストへ（保存・HTTP 送信用）。
pub fn to_text(value: &CommonJson) -> String {
    crate::shared::json_store::dump_compact(value)
}

// ---------------------------------------------------------------------
// 設定画面（バッチ BG 分）の表示状態
// ---------------------------------------------------------------------

/// 設定画面の種別（Python 版の各 View クラスに対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    Sticky,
    Honeypot,
    VcAutoStart,
    VoiceTrigger,
    RolePanel,
    RoleBulk,
    Auth,
    AuthQuestions,
    Ticket,
    TicketAdvanced,
    TicketAssignGuide,
    Muted,
    GlobalChat,
    BotFixer,
    Quest,
    QuestManual,
    Sns,
    PersonAnalysis,
    ServerAnalytics,
    Earthquake,
    WorldboxLink,
}

/// 設定画面1枚分の表示状態（Python 版は View オブジェクトに保持）。
#[derive(Debug, Clone)]
pub struct ScreenState {
    pub owner_id: u64,
    pub guild_id: u64,
    pub kind: ScreenKind,
    pub notice: Option<String>,
    /// bot_fixer の表示ページ。
    pub page: i64,
    /// bot_fixer の preset（"bot" = 他ボット制限 / "command" = コマンド制限）。
    pub fixer_area: String,
    /// bot_fixer の目的（"modes" = モード / "rates" = レート）。
    pub fixer_purpose: String,
    /// bot_fixer で選択中のアクション ID（レート編集対象）。
    pub fixer_action: Option<String>,
    /// auth_questions で選択中の質問インデックス。
    pub auth_question: Option<usize>,
    /// sns の platform preset（None は通常入口）。
    pub sns_platform: Option<String>,
    /// sns の live 入口かどうか。
    pub sns_live: bool,
    /// role_bulk で選択中のロール。
    pub bulk_role_id: Option<u64>,
    /// server_analytics の表示（"overview" / "heatmap"）。
    pub analytics_view: String,
    /// person_analysis の中心ユーザー。
    pub person_center: Option<u64>,
    /// 画面ごとの自由形式の状態（選択中の対象 ID 等）。
    pub fields: std::collections::HashMap<String, String>,
}

impl ScreenState {
    pub fn new(owner_id: u64, guild_id: u64, kind: ScreenKind) -> Self {
        ScreenState {
            owner_id,
            guild_id,
            kind,
            notice: None,
            page: 0,
            fixer_area: "command".to_string(),
            fixer_purpose: "modes".to_string(),
            fixer_action: None,
            auth_question: None,
            sns_platform: None,
            sns_live: false,
            bulk_role_id: None,
            analytics_view: "overview".to_string(),
            person_center: None,
            fields: std::collections::HashMap::new(),
        }
    }
}

// ---------------------------------------------------------------------
// globalchat の登録チャンネル（Python 版 global_channels.json）
// ---------------------------------------------------------------------

pub struct GlobalChatStore {
    pub channels: HashSet<i64>,
    pub limiter: GlobalChatLimiter,
    load_failed: bool,
    path: PathBuf,
}

impl GlobalChatStore {
    pub fn load() -> Self {
        let path = crate::features::game::data_file("global_channels.json");
        let mut load_failed = false;
        let mut channels = HashSet::new();
        if path.exists() {
            match read_json_file(&path) {
                Some(CommonJson::Arr(items)) => {
                    for item in items {
                        if let CommonJson::Int(n) = item {
                            channels.insert(n);
                        }
                    }
                }
                _ => {
                    // Python 版と同じく、読めなかったら空で上書きしない。
                    load_failed = true;
                    tracing::error!(
                        "グローバルチャット: 登録チャンネルの読み込みに失敗しました。保存を停止します"
                    );
                }
            }
        }
        GlobalChatStore {
            channels,
            limiter: GlobalChatLimiter::default(),
            load_failed,
            path,
        }
    }

    pub fn save(&self) {
        if self.load_failed {
            tracing::error!(
                "グローバルチャット: 読み込みに失敗した登録一覧を空で上書きしないよう、保存をスキップしました"
            );
            return;
        }
        let mut ids: Vec<i64> = self.channels.iter().copied().collect();
        ids.sort_unstable();
        let value = CommonJson::Arr(ids.into_iter().map(CommonJson::Int).collect());
        if let Err(error) = write_atomic(&self.path, &to_text(&value)) {
            tracing::error!("グローバルチャット: データの保存に失敗しました: {error}");
        }
    }

    pub fn set_connection(&mut self, channel_id: i64, connect: bool) {
        if connect {
            self.channels.insert(channel_id);
        } else {
            self.channels.remove(&channel_id);
        }
        self.save();
    }
}

// ---------------------------------------------------------------------
// ファイル保存の汎用ストア（analytics / person 用）
// ---------------------------------------------------------------------

/// {"guilds": {...}} 形式の JSON ドキュメントを保持するストア。
/// Python 版 DirtyFlush（100件/300秒）相当は runtime の定期 flush が担う。
pub struct DocStore {
    pub doc: CommonJson,
    pub dirty: usize,
    path: PathBuf,
}

impl DocStore {
    pub fn load(filename: &str) -> Self {
        let path = crate::features::game::data_file(filename);
        let doc = read_json_file(&path).unwrap_or(CommonJson::Obj(Vec::new()));
        DocStore {
            doc,
            dirty: 0,
            path,
        }
    }

    pub fn guild_entry(&mut self, guild_id: i64) -> &mut CommonJson {
        let key = guild_id.to_string();
        if !matches!(self.doc, CommonJson::Obj(_)) {
            self.doc = CommonJson::Obj(Vec::new());
        }
        let CommonJson::Obj(pairs) = &mut self.doc else {
            unreachable!()
        };
        let guilds_index = match pairs.iter().position(|(k, _)| k == "guilds") {
            Some(index) => index,
            None => {
                pairs.push(("guilds".to_string(), CommonJson::Obj(Vec::new())));
                pairs.len() - 1
            }
        };
        let guilds = &mut pairs[guilds_index].1;
        let CommonJson::Obj(entries) = guilds else {
            *guilds = CommonJson::Obj(Vec::new());
            let CommonJson::Obj(entries) = guilds else {
                unreachable!()
            };
            entries.push((key.clone(), CommonJson::Obj(Vec::new())));
            let (_, value) = entries.last_mut().expect("entry");
            return value;
        };
        if entries.iter().all(|(k, _)| k != &key) {
            entries.push((key.clone(), CommonJson::Obj(Vec::new())));
        }
        let (_, value) = entries.iter_mut().find(|(k, _)| *k == key).expect("entry");
        value
    }

    pub fn guild_view(&self, guild_id: i64) -> Option<&CommonJson> {
        self.doc.get("guilds")?.get(&guild_id.to_string())
    }

    pub fn mark_dirty(&mut self) {
        self.dirty += 1;
    }

    pub fn flush(&mut self) {
        if self.dirty == 0 {
            return;
        }
        self.dirty = 0;
        if let Err(error) = write_atomic(&self.path, &to_text(&self.doc)) {
            tracing::error!("保存に失敗しました ({}): {error}", self.path.display());
        }
    }
}

/// Obj へキーを差し替える（無ければ末尾に追加）。
pub fn set_obj_field(value: &mut CommonJson, key: &str, new_value: CommonJson) {
    if let CommonJson::Obj(pairs) = value {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
            slot.1 = new_value;
        } else {
            pairs.push((key.to_string(), new_value));
        }
    }
}

/// カウンタ Obj のキーを +1 する。
pub fn bump_counter(map: &mut CommonJson, key: &str) {
    if !matches!(map, CommonJson::Obj(_)) {
        *map = CommonJson::Obj(Vec::new());
    }
    if let CommonJson::Obj(pairs) = map {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
            if let CommonJson::Int(n) = slot.1 {
                slot.1 = CommonJson::Int(n + 1);
            } else {
                slot.1 = CommonJson::Int(1);
            }
        } else {
            pairs.push((key.to_string(), CommonJson::Int(1)));
        }
    }
}

// ---------------------------------------------------------------------
// 日報ストア（data/daily_report.json）
// ---------------------------------------------------------------------

pub struct DailyReportStore {
    pub state: ReportState,
    path: PathBuf,
}

impl DailyReportStore {
    pub fn load() -> Self {
        let path = crate::features::game::data_file("daily_report.json");
        let raw = read_json_file(&path).map(|v| to_daily(&v));
        DailyReportStore {
            state: clean_state(raw.as_ref()),
            path,
        }
    }

    pub fn flush(&self) {
        let value = from_daily(&self.state.to_json());
        if let Err(error) = write_atomic(&self.path, &to_text(&value)) {
            tracing::error!("日報の保存に失敗しました: {error}");
        }
    }
}

// ---------------------------------------------------------------------
// 地震の既読ストア（data/earthquake_feed.json）
// ---------------------------------------------------------------------

pub struct EarthquakeStore {
    pub posted: BTreeMap<String, PostState>,
    /// 起動後の初回ポーリングは baseline（投稿せず取り込むだけ）。
    pub baseline_done: bool,
    path: PathBuf,
}

impl EarthquakeStore {
    pub fn load() -> Self {
        let path = match std::env::var_os("EARTHQUAKE_FEED_PATH") {
            Some(p) => PathBuf::from(p),
            None => crate::features::game::data_file("earthquake_feed.json"),
        };
        let mut posted = BTreeMap::new();
        if let Some(doc) = read_json_file(&path) {
            if let Some(CommonJson::Obj(entries)) = doc.get("posted") {
                for (key, value) in entries {
                    posted.insert(
                        key.clone(),
                        PostState {
                            level: match value.get("level") {
                                Some(CommonJson::Int(n)) => *n,
                                _ => 0,
                            },
                            posted: matches!(value.get("posted"), Some(CommonJson::Bool(true))),
                            issue_time: match value.get("issue_time") {
                                Some(CommonJson::Str(s)) => s.clone(),
                                _ => String::new(),
                            },
                        },
                    );
                }
            }
        }
        EarthquakeStore {
            posted,
            baseline_done: false,
            path,
        }
    }

    pub fn save(&self) {
        let entries: Vec<(String, CommonJson)> = self
            .posted
            .iter()
            .map(|(key, state)| {
                (
                    key.clone(),
                    CommonJson::Obj(vec![
                        ("level".to_string(), CommonJson::Int(state.level)),
                        ("posted".to_string(), CommonJson::Bool(state.posted)),
                        (
                            "issue_time".to_string(),
                            CommonJson::Str(state.issue_time.clone()),
                        ),
                    ]),
                )
            })
            .collect();
        let doc = CommonJson::Obj(vec![("posted".to_string(), CommonJson::Obj(entries))]);
        if let Err(error) = write_atomic(&self.path, &to_text(&doc)) {
            tracing::warn!("地震情報の既読状態を保存できませんでした: {error}");
        }
    }
}

// ---------------------------------------------------------------------
// 擬似ターミナルの対話セッション
// ---------------------------------------------------------------------

pub struct TerminalSession {
    pub owner_id: u64,
    pub input: tokio::sync::mpsc::Sender<String>,
}

// ---------------------------------------------------------------------
// ログリングバッファ（!logs 用。Python 版 bot.log_buffer 相当）
// ---------------------------------------------------------------------

pub struct LogBuffer {
    pub lines: Mutex<VecDeque<String>>,
    pub capacity: usize,
}

/// プロセス共有のログバッファ（tracing レイヤと Data で同じ実体を使う）。
pub fn shared_log_buffer() -> Arc<LogBuffer> {
    static BUFFER: std::sync::OnceLock<Arc<LogBuffer>> = std::sync::OnceLock::new();
    BUFFER
        .get_or_init(|| Arc::new(LogBuffer::new(2000)))
        .clone()
}

impl LogBuffer {
    pub fn new(capacity: usize) -> Self {
        LogBuffer {
            lines: Mutex::new(VecDeque::new()),
            capacity,
        }
    }

    pub fn push(&self, line: String) {
        let mut lines = self.lines.lock().unwrap();
        if lines.len() >= self.capacity {
            lines.pop_front();
        }
        lines.push_back(line);
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.lines.lock().unwrap().iter().cloned().collect()
    }
}

// ---------------------------------------------------------------------
// 集約状態
// ---------------------------------------------------------------------

pub struct SupportOpsState {
    /// 設定画面（バッチ BG 分）の表示状態。メッセージ ID ごと。
    pub ui: Mutex<HashMap<u64, ScreenState>>,
    /// command_control のレートカウンタ（メモリ内、Python 版と同じ）。
    pub rate_counter: Mutex<RateCounter>,
    /// bot_control のレートカウンタ。
    pub bot_rate_counter: Mutex<RateCounter>,
    /// usage_stats（管理者向け総量統計＋コマンド時間帯カウンタ）。
    pub usage: Mutex<UsageStats>,
    /// muted の保存（KV namespace `muted`）。
    pub muted_entries: EntryStore,
    /// muted の期限タスク状態。
    pub muted_state: Mutex<MuteState>,
    /// globalchat の登録チャンネルと連投制限。
    pub globalchat: Mutex<GlobalChatStore>,
    /// server_analytics の収集データ。
    pub analytics: Mutex<DocStore>,
    /// person_analysis の交流グラフ。
    pub person: Mutex<DocStore>,
    /// 日報の購読状態。
    pub daily_report: Mutex<DailyReportStore>,
    /// 地震の既読状態。
    pub earthquake: Mutex<EarthquakeStore>,
    /// 擬似ターミナルの対話セッション（スレッドのチャンネル ID ごと）。
    pub terminal: Mutex<HashMap<u64, TerminalSession>>,
    /// !logs 用のログリングバッファ。
    pub log_buffer: Arc<LogBuffer>,
    /// status_updater の前回文言（Python 版 StatusUpdater.last_text）。
    pub status_last_text: Mutex<Option<String>>,
    /// server_analytics の VC 滞在計測（(guild, user) -> 参加時刻 epoch）。
    pub vc_joined: Mutex<HashMap<(i64, i64), f64>>,
    /// quest フィード取得の失敗回数（バックオフ用）。
    pub quest_failures: Mutex<u32>,
    /// sns フィード取得の失敗回数（キー: platform/key）。
    pub sns_failures: Mutex<HashMap<String, u32>>,
    /// ticket の自動削除タスクの中断ハンドル（ルーム ID ごと）。
    pub ticket_delete_tasks: Mutex<HashMap<u64, tokio::task::AbortHandle>>,
}

impl Default for SupportOpsState {
    fn default() -> Self {
        Self::new()
    }
}

impl SupportOpsState {
    pub fn new() -> Self {
        // muted の保存済みデータを期限タスク状態へ読み込む。
        let muted_entries = EntryStore::new(crate::logic::support::muted::NAMESPACE);
        let mut muted_state = MuteState::default();
        let snapshot = muted_entries.snapshot();
        if !snapshot.is_empty() {
            let doc = CommonJson::Obj(snapshot);
            crate::logic::support::muted::apply_data(&mut muted_state, &to_muted(&doc), true);
        }
        SupportOpsState {
            ui: Mutex::new(HashMap::new()),
            rate_counter: Mutex::new(RateCounter::new()),
            bot_rate_counter: Mutex::new(RateCounter::new()),
            usage: Mutex::new(UsageStats::new(now_unix())),
            muted_entries,
            muted_state: Mutex::new(muted_state),
            globalchat: Mutex::new(GlobalChatStore::load()),
            analytics: Mutex::new(DocStore::load("server_analytics.json")),
            person: Mutex::new(DocStore::load("person_analysis.json")),
            daily_report: Mutex::new(DailyReportStore::load()),
            earthquake: Mutex::new(EarthquakeStore::load()),
            terminal: Mutex::new(HashMap::new()),
            log_buffer: shared_log_buffer(),
            status_last_text: Mutex::new(None),
            vc_joined: Mutex::new(HashMap::new()),
            quest_failures: Mutex::new(0),
            sns_failures: Mutex::new(HashMap::new()),
            ticket_delete_tasks: Mutex::new(HashMap::new()),
        }
    }

    /// muted の1ギルド分を保存する（Python 版 Muted.save）。
    pub fn save_muted_guild(&self, guild_id: i64) {
        let state = self.muted_state.lock().unwrap();
        let value = crate::logic::support::muted::guild_value(&state, guild_id);
        drop(state);
        self.muted_entries
            .put(&guild_id.to_string(), from_muted(&value));
    }
}

/// 現在時刻（UNIX 秒、i64）。
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// JST の今日の日付キー（YYYY-MM-DD）。
pub fn jst_today_key(now_epoch: f64) -> String {
    // server_analytics::Date の ordinal は UNIX エポックからの日数。
    crate::logic::support::server_analytics::Date::from_ordinal(
        ((now_epoch + 9.0 * 3600.0) / 86400.0).floor() as i64,
    )
    .iso_key()
}

/// JST の現在時刻の「時」（0-23）。
pub fn jst_hour(now_epoch: f64) -> usize {
    let secs = (now_epoch as i64 + 9 * 3600).rem_euclid(86400);
    (secs / 3600) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::common::Json as C;

    #[test]
    fn json_convert_roundtrip() {
        let value = C::Obj(vec![
            ("a".into(), C::Int(3)),
            (
                "b".into(),
                C::Arr(vec![C::Str("x".into()), C::Bool(true), C::Num(1.5)]),
            ),
        ]);
        let muted = to_muted(&value);
        assert_eq!(from_muted(&muted), value);
        let ticket = to_ticket(&value);
        assert_eq!(from_ticket(&ticket), value);
    }

    #[test]
    fn doc_store_guild_entry() {
        let mut store = DocStore {
            doc: C::Obj(Vec::new()),
            dirty: 0,
            path: PathBuf::from("/nonexistent/test.json"),
        };
        set_obj_field(store.guild_entry(42), "days", C::Obj(Vec::new()));
        assert_eq!(
            store.guild_view(42).and_then(|g| g.get("days")),
            Some(&C::Obj(Vec::new()))
        );
        assert_eq!(store.guild_view(43), None);
    }

    #[test]
    fn bump_counter_works() {
        let mut map = C::Obj(Vec::new());
        bump_counter(&mut map, "u1");
        bump_counter(&mut map, "u1");
        bump_counter(&mut map, "u2");
        assert_eq!(map.get("u1"), Some(&C::Int(2)));
        assert_eq!(map.get("u2"), Some(&C::Int(1)));
    }

    #[test]
    fn log_buffer_caps() {
        let buffer = LogBuffer::new(3);
        for i in 0..5 {
            buffer.push(format!("line{i}"));
        }
        assert_eq!(buffer.snapshot(), vec!["line2", "line3", "line4"]);
    }

    #[test]
    fn jst_helpers() {
        // 2026-12-04 15:00 UTC = 2026-12-05 00:00 JST
        let epoch = 1796396400.0; // 2026-12-04T15:00:00Z
        assert_eq!(jst_hour(epoch), 0);
        assert_eq!(jst_today_key(epoch), "2026-12-05");
    }
}
