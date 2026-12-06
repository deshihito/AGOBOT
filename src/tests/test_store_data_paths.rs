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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:20:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:25:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:26:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:28:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:32:0)

// UNIMPLEMENTED: import core.game (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:33:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:34:0)

// UNIMPLEMENTED: import core.game.gambling (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:35:0)

// UNIMPLEMENTED: import core.game.zeta (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:36:0)

// UNIMPLEMENTED: import core.general.circulation (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:37:0)

// UNIMPLEMENTED: import core.general.items (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:38:0)

// UNIMPLEMENTED: import core.general.market (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:39:0)

// UNIMPLEMENTED: import core.support.usage_stats (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:40:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:41:0)

// UNIMPLEMENTED: function _clean_env: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:63:0)

// UNIMPLEMENTED: class DefaultPathRegressionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:67:0)

// UNIMPLEMENTED: class _MigrationBase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:91:0)

// UNIMPLEMENTED: class DataPathsHelperTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:117:0)

// UNIMPLEMENTED: class ItemsMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:192:0)

// UNIMPLEMENTED: class MarketMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:236:0)

// UNIMPLEMENTED: class EconomyPoolMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:255:0)

// UNIMPLEMENTED: class GamblingMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:273:0)

// UNIMPLEMENTED: class EloMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:293:0)

// UNIMPLEMENTED: class GameRecordsMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:309:0)

// UNIMPLEMENTED: class GameRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:325:0)

// UNIMPLEMENTED: class LotteryMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:340:0)

// UNIMPLEMENTED: class MiningMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:381:0)

// UNIMPLEMENTED: class PrisonMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:395:0)

// UNIMPLEMENTED: class UsageStatsMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:412:0)

// UNIMPLEMENTED: class VoiceRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:453:0)

// UNIMPLEMENTED: class ZetaMigrationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_store_data_paths.py:469:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    let mut REPO_ROOT = std::env::current_exe().unwrap().parents[1];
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
    let mut ALL_ENV_NAMES =
        STORES.iter().map(|(_, _, env)| env).collect() + vec!["ZETAMODOKI_CUSTOM_PATH"];
    unittest::main();
}
