//! 保存先パスずれ (core 再編成 #505–#514) の移行テスト。
//!
//! 再編成で各ストアモジュールが1階層深くなった際、保存先が本来の
//! ``<repo>/data/`` から ``<repo>/core/data/`` (zetamodoki_custom は
//! ``core/game/data/``) にずれていた。
//!
//! 移行読み取りの意味論 (2026-11-16 変更、PR #525 の MIQ と同じ方式):
//!
//! - 既定の保存先が ``<repo>/data/<file>`` を指すこと (パス回帰)
//! - 旧パスにだけデータがある場合は初回移行として読み込めること
//! - 両パスにある場合は正規パスが正で、旧パスは無視されること
//!   (旧意味論の stray 優先・マージは、経済リセット等の正規パス側の
//!   変更を凍結 stray が毎起動巻き戻すため廃止した)
//! - 両パスにある場合、警告ログは同じ stray につき1回だけ出ること
//! - 環境変数で保存先が指定されている場合は移行しないこと
//!
//! を13ストア分確認する。

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_store_data_paths.py:26:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_store_data_paths.py:28:0)

// project import `core.support` resolved via crate::

// project import `core.game` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// project import `core.game.zeta` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.general.market` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: function _clean_env: return type annotation has no Rust equivalent in v1 (tests/test_store_data_paths.py:63:0)

// UNIMPLEMENTED: class DefaultPathRegressionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:67:0)

// UNIMPLEMENTED: class _MigrationBase: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:91:0)

// UNIMPLEMENTED: class DataPathsHelperTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:117:0)

// UNIMPLEMENTED: class ItemsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:192:0)

// UNIMPLEMENTED: class MarketMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:236:0)

// UNIMPLEMENTED: class EconomyPoolMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:255:0)

// UNIMPLEMENTED: class GamblingMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:273:0)

// UNIMPLEMENTED: class EloMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:293:0)

// UNIMPLEMENTED: class GameRecordsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:309:0)

// UNIMPLEMENTED: class GameRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:325:0)

// UNIMPLEMENTED: class LotteryMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:340:0)

// UNIMPLEMENTED: class MiningMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:381:0)

// UNIMPLEMENTED: class PrisonMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:395:0)

// UNIMPLEMENTED: class UsageStatsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:412:0)

// UNIMPLEMENTED: class VoiceRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:453:0)

// UNIMPLEMENTED: class ZetaMigrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:469:0)

pub fn main() {
    {
        let _ = 0;
        let _ = format!(
            "{}",
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
        );
    };
    let mut REPO_ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    let mut STORES = vec![
        (items, "items.json", "ITEMS_DATA_PATH"),
        (market, "market.json", "MARKET_DATA_PATH"),
        (economy_pool, "economy_pool.json", "ECONOMY_POOL_DATA_PATH"),
        (gambling, "gambling.json", "GAMBLING_DATA_PATH"),
        (elo, "elo_ratings.json", "ELO_RATINGS_PATH"),
        (game_records, "game_records.json", "GAME_RECORDS_PATH"),
        (game_restore, "game_restore.json", "GAME_RESTORE_DATA_PATH"),
        (lottery, "lottery.json", "LOTTERY_DATA_PATH"),
        (mining, "mining.json", "MINING_DATA_PATH"),
        (prison, "prison.json", "PRISON_DATA_PATH"),
        (usage_stats, "usage_stats.json", "USAGE_STATS_PATH"),
        (
            voice_restore,
            "voice_restore.json",
            "VOICE_RESTORE_DATA_PATH",
        ),
    ];
    let mut ALL_ENV_NAMES = STORES
        .into_iter()
        .filter_map(|__comp_item| {
            let (_, _, env) = __comp_item.clone();
            Some(env)
        })
        .collect::<Vec<_>>()
        + vec!["ZETAMODOKI_CUSTOM_PATH".to_string()];
    unittest.main();
}
