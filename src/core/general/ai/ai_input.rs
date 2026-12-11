//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

// from __future__ import annotations (compile-time only)

// import base64 (mapped)

// import io (mapped)

// UNIMPLEMENTED: import `mimetypes` has no Rust mapping (core/general/ai/ai_input.py:6:0)

// import zipfile (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/ai/ai_input.py:8:0)

// typing import (Any) (erased)

pub const MAX_TEXT_CHARS: i64 = 24000;

pub const MAX_ATTACHMENTS: i64 = 4;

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

// UNIMPLEMENTED: function `attachment_mime` has unannotated parameter(s): attachment (core/general/ai/ai_input.py:32:0)

// UNIMPLEMENTED: function `has_image_attachment` has unannotated parameter(s): attachments (core/general/ai/ai_input.py:39:0)

// UNIMPLEMENTED: function `build_user_content` has unannotated parameter(s): attachments (core/general/ai/ai_input.py:43:0)

pub fn main() {
    let mut MAX_ATTACHMENT_BYTES = 8 * 1024 * 1024;
    let mut MAX_TOTAL_BYTES = 12 * 1024 * 1024;
    let mut IMAGE_TYPES = std::collections::HashSet::from([
        "image/jpeg".to_string(),
        "image/png".to_string(),
        "image/webp".to_string(),
    ]);
    let mut TEXT_EXTENSIONS = std::collections::HashSet::from([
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
    ]);
}
