//! Retry only API responses known to have failed before SQL execution.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/api_retry.py:2:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/api_retry.py:4:0)

// UNIMPLEMENTED: import collections.abc (/home/hatch/workspace/BOT-xlate-src/core/support/api_retry.py:5:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/api_retry.py:6:0)

const DEFAULT_DELAYS: (f64, f64, f64) = (0.5, 1.0, 2.0);

fn is_transient_error(exc: BaseException) -> bool {
    "True only for an explicit pre-execution API-unavailable response.";
    TRANSIENT_CODES.contains(&getattr(exc, "code", ()))
}

// UNIMPLEMENTED: function run_with_retry: parameter `operation` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/api_retry.py:18:0)

fn main() {
    let mut T = TypeVar("T");
    let mut TRANSIENT_CODES = frozenset(unimplemented!());
}
