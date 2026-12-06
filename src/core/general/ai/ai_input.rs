//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:2:0)

// UNIMPLEMENTED: import base64 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:4:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:5:0)

// UNIMPLEMENTED: import mimetypes (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:6:0)

// UNIMPLEMENTED: import xml.etree.ElementTree (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:8:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:9:0)

const MAX_TEXT_CHARS: i64 = 24000;

const MAX_ATTACHMENTS: i64 = 4;

const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

const IMAGE_UNSUPPORTED_MESSAGE: &str =
    "選択中のモデルは画像入力に対応していません。画像対応モデルを選んでください。";

// UNIMPLEMENTED: class AttachmentInputError: inheritance from ValueError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:28:0)

fn attachment_mime(attachment: Any) -> String {
    let mut content_type = getattr(attachment, "content_type", ()) || "".split(";", 1)[0].lower();
    if content_type {
        return content_type;
    }
    mimetypes::guess_type(getattr(attachment, "filename", ""))[0] || "application/octet-stream"
}

fn has_image_attachment(attachments: Vec<Any>) -> bool {
    attachments
        .iter()
        .any(|item| attachment_mime(*item).starts_with("image/"))
}

fn main() {
    let mut MAX_ATTACHMENT_BYTES = 8 * 1024 * 1024;
    let mut MAX_TOTAL_BYTES = 12 * 1024 * 1024;
    let mut IMAGE_TYPES = unimplemented!();
    let mut TEXT_EXTENSIONS = unimplemented!();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_input.py:43:0)
}
