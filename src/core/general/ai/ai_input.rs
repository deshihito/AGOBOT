//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `base64` has no Rust mapping (core/general/ai/ai_input.py:4:0)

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

// UNIMPLEMENTED: class AttachmentInputError: inheritance from ValueError is not supported in v1 (core/general/ai/ai_input.py:28:0)

// UNIMPLEMENTED: function `attachment_mime` has unannotated parameter(s): attachment (core/general/ai/ai_input.py:32:0)

// UNIMPLEMENTED: function `has_image_attachment` has unannotated parameter(s): attachments (core/general/ai/ai_input.py:39:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_input.py:43:0)

pub fn main() {
    let mut MAX_ATTACHMENT_BYTES = 8 * 1024 * 1024;
    let mut MAX_TOTAL_BYTES = 12 * 1024 * 1024;
    let mut IMAGE_TYPES = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
    let mut TEXT_EXTENSIONS = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
}
