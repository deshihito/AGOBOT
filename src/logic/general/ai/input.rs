//! 元: core/general/ai/ai_input.py
//!
//! `!ai` 用の添付ファイル検査と OpenAI 互換画像入力の生成。
//! 添付のバイト列は配線側が読み取って渡す。PDF / DOCX のテキスト抽出は
//! 抽出関数として受ける（原本は pypdf / zip+XML でその場で抽出する）。

use super::{b64_encode, char_len, obj, Json};

/// 添付1件の上限バイト数。
pub const MAX_ATTACHMENT_BYTES: usize = 8 * 1024 * 1024;
/// 添付合計の上限バイト数。
pub const MAX_TOTAL_BYTES: usize = 12 * 1024 * 1024;
/// テキスト添付の合計文字数上限。
pub const MAX_TEXT_CHARS: usize = 24_000;
/// 添付の最大個数。
pub const MAX_ATTACHMENTS: usize = 4;
/// 画像として渡せる MIME。
pub const IMAGE_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];
/// DOCX の MIME。
pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
/// 選択中のモデルが画像入力に未対応のときの文。
pub const IMAGE_UNSUPPORTED_MESSAGE: &str =
    "選択中のモデルは画像入力に対応していません。画像対応モデルを選んでください。";

/// テキストとして受け付ける拡張子。
pub const TEXT_EXTENSIONS: &[&str] = &[
    ".txt", ".md", ".csv", ".tsv", ".json", ".jsonl", ".xml", ".yaml", ".yml", ".log", ".py",
    ".js", ".ts", ".tsx", ".jsx", ".html", ".css", ".sql", ".toml", ".ini", ".sh", ".java", ".c",
    ".h", ".cpp", ".rs", ".go",
];

/// 検査対象の添付（バイト列は読み取り済みのものを受け取る）。
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub filename: String,
    pub content_type: Option<String>,
    /// 申告サイズ（原本の `attachment.size`）。
    pub size: i64,
    pub data: Vec<u8>,
}

/// 添付の MIME を決める。content_type があればその先頭部分を小文字化し、
/// 無ければ拡張子から推定する。
/// 原本は `mimetypes.guess_type`（OS の表を含む）を使うため、ここでは
/// 主要な拡張子だけを表に持つ（未知の拡張子は application/octet-stream）。
pub fn attachment_mime(attachment: &Attachment) -> String {
    let content_type = attachment
        .content_type
        .as_deref()
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_lowercase();
    if !content_type.is_empty() {
        return content_type;
    }
    guess_mime(&attachment.filename)
}

fn guess_mime(filename: &str) -> String {
    let Some(dot) = filename.rfind('.') else {
        return "application/octet-stream".to_string();
    };
    let ext = filename[dot + 1..].to_lowercase();
    let mime = match ext.as_str() {
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "json" => "application/json",
        "xml" => "text/xml",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "py" => "text/x-python",
        "js" => "text/javascript",
        "ts" => "text/typescript",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    };
    mime.to_string()
}

/// 画像添付が含まれているか。
pub fn has_image_attachment(attachments: &[Attachment]) -> bool {
    attachments
        .iter()
        .any(|item| attachment_mime(item).starts_with("image/"))
}

/// 生成されるユーザー本文。
#[derive(Debug, Clone, PartialEq)]
pub enum UserContent {
    /// テキストのみ。
    Text(String),
    /// テキスト + 画像パート（OpenAI 互換の content 配列）。
    Parts(Vec<Json>),
}

/// テキスト添付は本文化し、対応モデルに限り画像を data URI で渡す。
/// PDF / DOCX の抽出は `extract_pdf` / `extract_docx` が担い、失敗時は
/// Err を返す（原本の「読み取れませんでした」文言に対応）。
pub fn build_user_content(
    prompt: &str,
    attachments: &[Attachment],
    images_supported: bool,
    extract_pdf: &dyn Fn(&[u8]) -> Result<String, String>,
    extract_docx: &dyn Fn(&[u8]) -> Result<String, String>,
) -> Result<UserContent, String> {
    if attachments.len() > MAX_ATTACHMENTS {
        return Err(format!("添付は一度に{MAX_ATTACHMENTS}個までです。"));
    }
    let has_image = attachments
        .iter()
        .any(|item| attachment_mime(item).starts_with("image/"));
    if has_image && !images_supported {
        return Err(IMAGE_UNSUPPORTED_MESSAGE.to_string());
    }

    let mut sections: Vec<String> = Vec::new();
    if !prompt.trim().is_empty() {
        sections.push(prompt.trim().to_string());
    }
    let mut image_parts: Vec<Json> = Vec::new();
    let mut text_size = 0usize;
    let mut total_bytes = 0usize;
    for item in attachments {
        let filename = &item.filename;
        let mime = attachment_mime(item);
        if item.size > MAX_ATTACHMENT_BYTES as i64 {
            return Err(format!("{filename}: 添付サイズは8MBまでです。"));
        }
        if IMAGE_TYPES.contains(&mime.as_str()) {
            if item.data.len() > MAX_ATTACHMENT_BYTES {
                return Err(format!("{filename}: 添付サイズは8MBまでです。"));
            }
            total_bytes += item.data.len();
            if total_bytes > MAX_TOTAL_BYTES {
                return Err("添付ファイルの合計サイズは12MBまでです。".to_string());
            }
            let encoded = b64_encode(&item.data);
            image_parts.push(obj(vec![
                ("type", Json::Str("image_url".into())),
                (
                    "image_url",
                    obj(vec![(
                        "url",
                        Json::Str(format!("data:{mime};base64,{encoded}")),
                    )]),
                ),
            ]));
            continue;
        }

        let suffix = if filename.contains('.') {
            let ext = filename.rsplit('.').next().unwrap_or("");
            format!(".{}", ext.to_lowercase())
        } else {
            String::new()
        };
        let is_pdf = suffix == ".pdf" || mime == "application/pdf";
        let is_docx = suffix == ".docx" || mime == DOCX_MIME;
        if !TEXT_EXTENSIONS.contains(&suffix.as_str())
            && !mime.starts_with("text/")
            && !is_pdf
            && !is_docx
        {
            return Err(format!(
                "{filename}: 対応形式はJPG/PNG/WEBP画像、PDF、DOCX、テキスト系ファイルです。"
            ));
        }
        if item.data.len() > MAX_ATTACHMENT_BYTES {
            return Err(format!("{filename}: 添付サイズは8MBまでです。"));
        }
        total_bytes += item.data.len();
        if total_bytes > MAX_TOTAL_BYTES {
            return Err("添付ファイルの合計サイズは12MBまでです。".to_string());
        }
        let text = if is_pdf {
            let extracted = extract_pdf(&item.data)
                .map_err(|_| format!("{filename}: PDFからテキストを読み取れませんでした。"))?;
            if extracted.trim().is_empty() {
                return Err(format!(
                    "{filename}: テキストを抽出できません。画像PDFは未対応です。"
                ));
            }
            extracted
        } else if is_docx {
            extract_docx(&item.data)
                .map_err(|_| format!("{filename}: DOCXからテキストを読み取れませんでした。"))?
        } else {
            decode_utf8_sig(&item.data)
                .ok_or_else(|| format!("{filename}: UTF-8のテキストファイルを指定してください。"))?
        };
        if text_size + char_len(&text) > MAX_TEXT_CHARS {
            return Err("テキスト添付の合計は24,000文字までです。".to_string());
        }
        text_size += char_len(&text);
        sections.push(format!("【添付ファイル: {filename}】\n{text}"));
    }

    if sections.is_empty() {
        sections.push("添付内容を確認して回答してください。".to_string());
    }
    let text_content = sections
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n");
    if image_parts.is_empty() {
        return Ok(UserContent::Text(text_content));
    }
    let mut parts = vec![obj(vec![
        ("type", Json::Str("text".into())),
        ("text", Json::Str(text_content)),
    ])];
    parts.extend(image_parts);
    Ok(UserContent::Parts(parts))
}

/// UTF-8（BOM 付き可）として読む。失敗時は None。
fn decode_utf8_sig(data: &[u8]) -> Option<String> {
    let text = String::from_utf8(data.to_vec()).ok()?;
    Some(text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn att(filename: &str, content_type: Option<&str>, data: &[u8]) -> Attachment {
        Attachment {
            filename: filename.to_string(),
            content_type: content_type.map(|s| s.to_string()),
            size: data.len() as i64,
            data: data.to_vec(),
        }
    }

    fn no_extract(_: &[u8]) -> Result<String, String> {
        Err("not implemented".to_string())
    }

    #[test]
    fn mime_matches_python() {
        // オラクル: attachment_mime
        assert_eq!(
            attachment_mime(&att("a.txt", Some("text/plain; charset=utf-8"), b"")),
            "text/plain"
        );
        assert_eq!(attachment_mime(&att("a.md", None, b"")), "text/markdown");
        assert_eq!(
            attachment_mime(&att("a.py", Some(""), b"")),
            "text/x-python"
        );
        assert_eq!(attachment_mime(&att("x.png", None, b"")), "image/png");
        assert_eq!(
            attachment_mime(&att("x.zzz", None, b"")),
            "application/octet-stream"
        );
        assert_eq!(
            attachment_mime(&att("README", None, b"")),
            "application/octet-stream"
        );
    }

    #[test]
    fn has_image_matches_python() {
        assert!(has_image_attachment(&[att("x.png", None, b"")]));
        assert!(!has_image_attachment(&[att(
            "x.txt",
            Some("text/plain"),
            b""
        )]));
    }

    #[test]
    fn build_content_matches_python() {
        // オラクル: build_user_content
        let result = build_user_content(
            "質問",
            &[att("a.txt", Some("text/plain"), "こんにちは".as_bytes())],
            false,
            &no_extract,
            &no_extract,
        )
        .unwrap();
        assert_eq!(
            result,
            UserContent::Text("質問\n\n【添付ファイル: a.txt】\nこんにちは".to_string())
        );

        let result = build_user_content(
            "見て",
            &[att("x.png", Some("image/png"), b"\x89PNG")],
            true,
            &no_extract,
            &no_extract,
        )
        .unwrap();
        match result {
            UserContent::Parts(parts) => {
                assert_eq!(parts.len(), 2);
                assert_eq!(parts[0].get("text").unwrap().as_str(), Some("見て"));
                let url = parts[1]
                    .get("image_url")
                    .and_then(|u| u.get("url"))
                    .and_then(|u| u.as_str())
                    .unwrap();
                assert_eq!(url, "data:image/png;base64,iVBORw==");
            }
            other => panic!("{other:?}"),
        }

        let result = build_user_content("質問のみ", &[], false, &no_extract, &no_extract).unwrap();
        assert_eq!(result, UserContent::Text("質問のみ".to_string()));
        let result = build_user_content("", &[], false, &no_extract, &no_extract).unwrap();
        assert_eq!(
            result,
            UserContent::Text("添付内容を確認して回答してください。".to_string())
        );
    }

    #[test]
    fn build_content_errors_match_python() {
        // オラクル: build_user_content のエラーケース
        let many: Vec<Attachment> = (0..5)
            .map(|i| att(&format!("f{i}.txt"), Some("text/plain"), b"x"))
            .collect();
        assert_eq!(
            build_user_content("q", &many, false, &no_extract, &no_extract).unwrap_err(),
            "添付は一度に4個までです。"
        );
        assert_eq!(
            build_user_content(
                "q",
                &[att("x.png", Some("image/png"), b"12")],
                false,
                &no_extract,
                &no_extract
            )
            .unwrap_err(),
            IMAGE_UNSUPPORTED_MESSAGE
        );
        assert_eq!(
            build_user_content(
                "q",
                &[att("x.exe", Some("application/octet-stream"), b"12")],
                false,
                &no_extract,
                &no_extract
            )
            .unwrap_err(),
            "x.exe: 対応形式はJPG/PNG/WEBP画像、PDF、DOCX、テキスト系ファイルです。"
        );
        let mut big = att("a.txt", Some("text/plain"), b"12");
        big.size = 9 * 1024 * 1024;
        assert_eq!(
            build_user_content("q", &[big], false, &no_extract, &no_extract).unwrap_err(),
            "a.txt: 添付サイズは8MBまでです。"
        );
        assert_eq!(
            build_user_content(
                "q",
                &[att("a.txt", Some("text/plain"), b"\xff\xfe")],
                false,
                &no_extract,
                &no_extract
            )
            .unwrap_err(),
            "a.txt: UTF-8のテキストファイルを指定してください。"
        );
        assert_eq!(MAX_ATTACHMENT_BYTES, 8_388_608);
        assert_eq!(MAX_TOTAL_BYTES, 12_582_912);
        assert_eq!(MAX_TEXT_CHARS, 24_000);
        assert_eq!(MAX_ATTACHMENTS, 4);
    }

    #[test]
    fn build_content_pdf_paths() {
        let ok_pdf = |_: &[u8]| Ok("PDF本文".to_string());
        let result = build_user_content(
            "q",
            &[att("a.pdf", Some("application/pdf"), b"%PDF")],
            false,
            &ok_pdf,
            &no_extract,
        )
        .unwrap();
        assert_eq!(
            result,
            UserContent::Text("q\n\n【添付ファイル: a.pdf】\nPDF本文".to_string())
        );
        // 抽出失敗と空テキストは文言が分かれる（原本どおり）
        assert_eq!(
            build_user_content(
                "q",
                &[att("a.pdf", Some("application/pdf"), b"%PDF")],
                false,
                &no_extract,
                &no_extract
            )
            .unwrap_err(),
            "a.pdf: PDFからテキストを読み取れませんでした。"
        );
        let empty_pdf = |_: &[u8]| Ok("  ".to_string());
        assert_eq!(
            build_user_content(
                "q",
                &[att("a.pdf", Some("application/pdf"), b"%PDF")],
                false,
                &empty_pdf,
                &no_extract
            )
            .unwrap_err(),
            "a.pdf: テキストを抽出できません。画像PDFは未対応です。"
        );
    }
}
