//! Retry only API responses known to have failed before SQL execution.

use std::collections::HashSet;

// from __future__ import annotations (compile-time only)

// import time (mapped)

// UNIMPLEMENTED: import `collections.abc` has no Rust mapping (core/support/api_retry.py:5:0)

// UNIMPLEMENTED: import `typing` has runtime use (TypeVar) and is not erased (core/support/api_retry.py:6:0)

pub fn __data_TRANSIENT_CODES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["API_UNAVAILABLE".to_string()])
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>()
    })
}

pub const DEFAULT_DELAYS: (f64, f64, f64) = (0.5, 1.0, 2.0);

pub fn is_transient_error(exc: BaseException) -> bool {
    __data_TRANSIENT_CODES().contains(&getattr(exc, "code", ()))
}

// UNIMPLEMENTED: function `run_with_retry` has unannotated parameter(s): operation (core/support/api_retry.py:18:0)

pub fn main() {
    let mut T = TypeVar("T");
}
