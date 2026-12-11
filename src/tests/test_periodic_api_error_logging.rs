//! 周期処理の API 接続エラーのログ衛生の回帰テスト。
//!
//! Bot 自前 API は api/ を含むデプロイのたびに再起動されるため、周期処理が
//! その瞬間に API を叩くと接続不可（APIError code=API_CONNECTION_ERROR）に
//! なる。これは想定内・自己回復（次周期で再試行）なので、ERROR+traceback
//! ではなく WARNING 1行で残す。それ以外の失敗は従来どおり ERROR+traceback。

// import logging (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_periodic_api_error_logging.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_periodic_api_error_logging.py:11:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_periodic_api_error_logging.py:12:0)

pub use crate::core::game::rta::worker::WorkerMixin;

// UNIMPLEMENTED: project import `core.game.seizon.cog` has unresolved symbol(s): FujoSurvival (tests/test_periodic_api_error_logging.py:15:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::api_client::is_connection_error;
// UNIMPLEMENTED: project import `core.support.api_client` has unresolved symbol(s): APIError (tests/test_periodic_api_error_logging.py:17:0)

// UNIMPLEMENTED: project import `core.support.public_ranking.cog` has unresolved symbol(s): PublicRankingCog (tests/test_periodic_api_error_logging.py:18:0)

// UNIMPLEMENTED: function `_single_record` has unannotated parameter(s): cm (tests/test_periodic_api_error_logging.py:24:0)

// UNIMPLEMENTED: class IsConnectionErrorTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:29:0)

// UNIMPLEMENTED: class _Worker: inheritance from WorkerMixin is not supported in v1 (tests/test_periodic_api_error_logging.py:47:0)

// UNIMPLEMENTED: function _make_worker: return type annotation has no Rust equivalent in v1 (tests/test_periodic_api_error_logging.py:51:0)

// UNIMPLEMENTED: class ReminderWorkerLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:59:0)

pub fn _make_fujo(error: BaseException) -> FujoSurvival {
    let mut cog = FujoSurvival.__new__(FujoSurvival);
    cog.bot = todo!("UNIMPLEMENTED: `types.SimpleNamespace()` has no Rust equivalent");
    cog.users = serde_json::json!({});
    cog.users_loaded = true;
    cog._ensure_users = AsyncMock();
    cog
}

// UNIMPLEMENTED: class SeizonLoopLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:95:0)

// UNIMPLEMENTED: class PublicRankingLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:129:0)

pub fn main() {
    let mut CONN_ERROR = APIError("自前DB APIに接続できません");
    let mut OTHER_API_ERROR = APIError("DB API request failed");
    unittest.main();
}
