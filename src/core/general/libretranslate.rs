//! Small async client for a self-hosted LibreTranslate instance.

// from __future__ import annotations (compile-time only)

// import os (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/libretranslate.py:7:0)

#[derive(Clone, Debug)]
pub struct LibreTranslateError {
    pub message: String,
}
impl LibreTranslateError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for LibreTranslateError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class LibreTranslateClient: field `base_url` has no usable type annotation (from the __init__ parameter) (core/general/libretranslate.py:14:0)

fn main() {}
