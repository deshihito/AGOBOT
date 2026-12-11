//! Retry only API responses known to have failed before SQL execution.

use std::collections::HashSet;

// from __future__ import annotations (compile-time only)

// import time (mapped)

// UNIMPLEMENTED: import `collections.abc` has no Rust mapping (core/support/api_retry.py:5:0)

// UNIMPLEMENTED: import `typing` has runtime use (TypeVar) and is not erased (core/support/api_retry.py:6:0)

pub const DEFAULT_DELAYS: (f64, f64, f64) = (0.5, 1.0, 2.0);

pub fn is_transient_error(exc: BaseException) -> bool {
    TRANSIENT_CODES.contains(&getattr(exc, "code", ()))
}

// UNIMPLEMENTED: function `run_with_retry` has unannotated parameter(s): operation (core/support/api_retry.py:18:0)

pub fn main() {
    let mut T = TypeVar("T");
    let mut TRANSIENT_CODES = std::collections::HashSet::from(["API_UNAVAILABLE".to_string()])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
}
