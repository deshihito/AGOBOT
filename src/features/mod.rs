//! Discord 配線層（コマンド / View / イベント）。
//! 配置は src/logic と同じカテゴリ分け。ロジックは呼ばずに持たない。
pub mod game;
pub mod general;
pub mod support;

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Instant;

use crate::logic::general::omikuji::CooldownTracker;

/// Bot 全体で共有する配線側の状態。
/// ロジック本体は持たず、クールダウンや開催中チャンネルの管理だけを行う。
pub struct Data {
    /// クールダウン計測用の単調時計の起点。
    started_at: Instant,
    /// おみくじの再投稿クールダウン（元: OmikujiCog の `_last_posted`）。
    pub omikuji_cooldowns: Mutex<CooldownTracker>,
    /// 価値観ゲージを開催中のチャンネル ID（元: Gauge.channels のキー）。
    pub gauge_active_channels: Mutex<HashSet<u64>>,
    /// サーバーアシストの設定ストア（guild_settings を shared KV で保持）。
    pub guild_settings: support::GuildSettingsStore,
    /// サーバーアシストの実行時状態（エントリ保存・クールダウン・ロック）。
    pub assist: support::AssistState,
}

impl Default for Data {
    fn default() -> Self {
        Self::new()
    }
}

impl Data {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            omikuji_cooldowns: Mutex::new(CooldownTracker::new()),
            gauge_active_channels: Mutex::new(HashSet::new()),
            guild_settings: support::GuildSettingsStore::new(),
            assist: support::AssistState::new(),
        }
    }

    /// 起動からの経過秒（Python 版 `time.monotonic()` と同じ単調時計の役割）。
    pub fn monotonic_now(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }
}

/// 配線層共通のエラー型。
pub type Error = Box<dyn std::error::Error + Send + Sync>;
/// 配線層共通の poise コンテキスト。
pub type Context<'a> = poise::Context<'a, Data, Error>;
