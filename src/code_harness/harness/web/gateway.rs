//! Model gateway: the only component that holds the DeepAI key.
//!
//! Worker processes call it with a per-run bearer token. The gateway checks
//! the token, enforces the free-only rule, and forwards to DeepAI Code.
//! With AGO_HARNESS_FAKE_MODEL=1 it serves a scripted fake instead (tests).

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import secrets (mapped)

// import threading (mapped)

pub use crate::code_harness::harness::deepai::DeepAIError;
pub use crate::code_harness::harness::deepai::FakeDeepAIClient;
// UNIMPLEMENTED: project import `deepai` has unresolved symbol(s): DeepAIClient (code-harness/harness/web/gateway.py:13:0)

// UNIMPLEMENTED: class ModelGateway: field `_lock` has no usable type annotation (from the __init__ parameter) (code-harness/harness/web/gateway.py:16:0)

fn main() {}
