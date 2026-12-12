//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

use std::collections::HashSet;

use serde_json::Value;

// from __future__ import annotations (compile-time only)

// import base64 (mapped)

// import io (mapped)

// UNIMPLEMENTED: import `mimetypes` has no Rust mapping (core/general/ai/ai_input.py:6:0)

// import zipfile (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/ai/ai_input.py:8:0)

// typing import (Any) (erased)

pub fn __data_MAX_ATTACHMENT_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 8 * 1024 * 1024)
}

pub fn __data_MAX_TOTAL_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 12 * 1024 * 1024)
}

pub const MAX_TEXT_CHARS: i64 = 24000;

pub const MAX_ATTACHMENTS: i64 = 4;

pub fn __data_IMAGE_TYPES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "image/jpeg".to_string(),
            "image/png".to_string(),
            "image/webp".to_string(),
        ])
    })
}

pub fn __data_TEXT_EXTENSIONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            ".txt".to_string(),
            ".md".to_string(),
            ".csv".to_string(),
            ".tsv".to_string(),
            ".json".to_string(),
            ".jsonl".to_string(),
            ".xml".to_string(),
            ".yaml".to_string(),
            ".yml".to_string(),
            ".log".to_string(),
            ".py".to_string(),
            ".js".to_string(),
            ".ts".to_string(),
            ".tsx".to_string(),
            ".jsx".to_string(),
            ".html".to_string(),
            ".css".to_string(),
            ".sql".to_string(),
            ".toml".to_string(),
            ".ini".to_string(),
            ".sh".to_string(),
            ".java".to_string(),
            ".c".to_string(),
            ".h".to_string(),
            ".cpp".to_string(),
            ".rs".to_string(),
            ".go".to_string(),
        ])
    })
}

pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

pub const IMAGE_UNSUPPORTED_MESSAGE: &str =
    "選択中のモデルは画像入力に対応していません。画像対応モデルを選んでください。";

#[derive(Clone, Debug)]
pub struct AttachmentInputError {
    pub message: String,
}
impl AttachmentInputError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for AttachmentInputError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn attachment_mime(attachment: &Value) -> String {
    let mut content_type = {
        let __v = (attachment
            .get("content_type")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if __v {
            __v
        } else {
            ""
        }
    }
    .split(";", 1)[0 as usize]
        .lower();
    if content_type {
        return content_type;
    }
    mimetypes.guess_type(
        attachment
            .get("filename")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()),
    )[0 as usize]
        || !("application/octet-stream").is_empty()
}

pub fn has_image_attachment(attachments: Vec<Value>) -> bool {
    attachments
        .iter()
        .any(|item| attachment_mime(&*item).starts_with(&"image/"))
}

// UNIMPLEMENTED: function build_user_content: return type annotation has no Rust equivalent in v1 (core/general/ai/ai_input.py:43:0)

fn main() {}
