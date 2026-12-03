//! meme 作成のテキスト整形・フォント解決・レイアウト計算。
//! 元: core/general/meme.py（テキスト整形は core/general/miq/miq.py の `_miq_clean_text`）
//!
//! 画像そのものの描画（PIL）と Discord のモーダル/添付待ち配線は対象外。
//! ここでは描画の前段にある純粋ロジックだけを移植する:
//! テキストの整形と検証、フォント選択、ベース画像のレイアウト数値、
//! 添付の画像判定、サイズ上限の計算。

/// 生成画像の最大の一辺 (px)。
pub const MEME_MAX_EDGE: i64 = 1200;
/// 上/下テキストそれぞれの最大文字数。
pub const MEME_MAX_TEXT: usize = 100;
/// ベース画像の取得上限。
pub const MEME_MAX_IMAGE_BYTES: i64 = 8 * 1024 * 1024;
/// パネル経由フローで画像投稿を待つ秒数。
pub const MEME_WAIT_TIMEOUT: f64 = 120.0;
/// 画像とみなす拡張子。
pub const MEME_IMAGE_EXTS: [&str; 6] = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"];
/// ベース画像のピクセル数上限（render_meme_png の検証値）。
pub const MEME_MAX_PIXELS: i64 = 60_000_000;
/// テキストが両方空のときのエラー（render_meme_png の ValueError）。
pub const ERR_NO_TEXT: &str = "上テキストと下テキストのどちらかは必要です";
/// モーダル送信時にテキストが両方空のときのエラー。
pub const ERR_NO_TEXT_MODAL: &str = "上テキストと下テキストのどちらかは入力してください。";
/// ピクセル数超過のエラー。
pub const ERR_TOO_MANY_PIXELS: &str = "画像のピクセル数が大きすぎます";
/// ベース画像が無いときのエラー。
pub const ERR_NO_IMAGE: &str = "ベース画像がありません";

// ---------------------------------------------------------------------------
// MIQ のテキスト整形（core/general/miq/miq.py の _miq_clean_text）
// ---------------------------------------------------------------------------

/// `_miq_clean_text` の切り詰め上限。
pub const MIQ_MAX_CHARS: usize = 400;

/// Python の str.strip() に合わせたトリム（空白＋ \x1c-\x1f も落とす）。
fn py_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

fn py_rstrip(s: &str) -> &str {
    s.trim_end_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `<a?:\w+:\d+>`（カスタム絵文字記法）を除去する。
/// Python の `\d` は Unicode の数字にも一致するため is_ascii_digit ではなく
/// is_digit(10) を使う。
#[allow(clippy::is_digit_ascii_radix)]
fn remove_custom_emoji(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let mut matched = None;
        if chars[i] == '<' {
            let mut j = i + 1;
            if j < chars.len() && chars[j] == 'a' {
                j += 1;
            }
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                let name_start = j;
                while j < chars.len() && is_word(chars[j]) {
                    j += 1;
                }
                if j > name_start && j < chars.len() && chars[j] == ':' {
                    j += 1;
                    let digit_start = j;
                    while j < chars.len() && chars[j].is_digit(10) {
                        j += 1;
                    }
                    if j > digit_start && j < chars.len() && chars[j] == '>' {
                        matched = Some(j + 1);
                    }
                }
            }
        }
        match matched {
            Some(end) => i = end,
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// discord.py の `remove_markdown`（ignore_links=True）の再現。
///
/// 正規表現 `(?:URL|markdown)` を MULTILINE で置換する処理を手実装したもの。
/// URL にマッチした部分はそのまま残り、markdown 側にマッチした部分
/// （記号 `_ \ ~ | * \`` 、行頭の `> ` / `#`〜`###` / `-`、 `[text](url)` 記法）
/// は取り除かれる。
pub fn remove_markdown(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let is_space = |c: char| c.is_whitespace();
    let line_start = |i: usize| i == 0 || chars[i - 1] == '\n';

    // URL: <scheme://...> 形式
    let url_angle = |i: usize| -> Option<usize> {
        if chars[i] != '<' {
            return None;
        }
        let mut j = i + 1;
        let seg_start = j;
        while j < n && ![':', ' ', '>'].contains(&chars[j]) {
            j += 1;
        }
        if j == seg_start {
            return None;
        }
        if !(chars[j] == ':' && chars.get(j + 1) == Some(&'/') && chars.get(j + 2) == Some(&'/')) {
            return None;
        }
        j += 3;
        let body_start = j;
        while j < n && chars[j] != ' ' && chars[j] != '>' {
            j += 1;
        }
        if j == body_start || j >= n || chars[j] != '>' {
            return None;
        }
        Some(j + 1)
    };
    // URL: http:// / https:// / steam:// 形式
    let url_bare = |i: usize| -> Option<usize> {
        let rest: String = chars[i..].iter().collect();
        let scheme_len = ["https://", "http://", "steam://"]
            .iter()
            .find(|s| rest.starts_with(*s))
            .map(|s| s.chars().count())?;
        let start = i + scheme_len;
        let mut end = start;
        while end < n && !is_space(chars[end]) && chars[end] != '<' {
            end += 1;
        }
        // [^\s<]+ の後に末尾文字クラス [^<.,:;"'\]\s] が1文字必要。
        // 貪欲に末尾から探す（全体で最低2文字）。
        let mut t = end;
        while t > start + 1 {
            let last = chars[t - 1];
            if !['<', '.', ',', ':', ';', '"', '\'', ']'].contains(&last) && !is_space(last) {
                return Some(t);
            }
            t -= 1;
        }
        None
    };
    // markdown リンク記法 \[.+\]\(.+\)（同じ行の中だけ）
    let md_link = |i: usize| -> Option<usize> {
        if chars[i] != '[' {
            return None;
        }
        let mut line_end = i;
        while line_end < n && chars[line_end] != '\n' {
            line_end += 1;
        }
        let mut q = line_end;
        while q > i + 1 {
            q -= 1;
            if chars[q] != ')' {
                continue;
            }
            let mut p = q;
            while p > i + 2 {
                p -= 1;
                if p + 3 <= q && chars[p] == ']' && chars[p + 1] == '(' {
                    return Some(q + 1);
                }
            }
        }
        None
    };

    let mut out: Vec<char> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        // URL はそのまま残す
        if let Some(end) = url_angle(i).or_else(|| url_bare(i)) {
            out.extend_from_slice(&chars[i..end]);
            i = end;
            continue;
        }
        let c = chars[i];
        // 単独の markdown 記号
        if ['_', '\\', '~', '|', '*', '`'].contains(&c) {
            i += 1;
            continue;
        }
        if line_start(i) {
            // ^>(?:>>)?\s
            if c == '>' {
                let mut j = i + 1;
                if chars[j..].starts_with(&['>', '>']) {
                    j += 2;
                }
                if j < n && is_space(chars[j]) {
                    i = j + 1;
                    continue;
                }
            }
            // ^#{1,3}
            if c == '#' {
                let mut j = i;
                while j < n && chars[j] == '#' && j - i < 3 {
                    j += 1;
                }
                i = j;
                continue;
            }
            // ^\s*-（\s* は0文字でもよい）
            {
                let mut j = i;
                while j < n && is_space(chars[j]) {
                    j += 1;
                }
                if j < n && chars[j] == '-' {
                    i = j + 1;
                    continue;
                }
            }
        }
        if let Some(end) = md_link(i) {
            i = end;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.into_iter().collect()
}

/// 引用テキストの整形（miq.py の `_miq_clean_text`）。
///
/// カスタム絵文字記法と markdown を除去し、制御文字を空白化、
/// 3つ以上の改行を2つに畳み、400字を超えたら末尾を「…」で切る。
pub fn miq_clean_text(text: &str) -> String {
    let text = remove_custom_emoji(text);
    let text = remove_markdown(&text);
    let mut stage = String::with_capacity(text.len());
    for ch in text.chars() {
        let o = ch as u32;
        if ch == '\n' {
            stage.push(ch);
        } else if ch == '\t' || o < 0x20 {
            stage.push(' ');
        } else if o == 0x200B || o == 0xFEFF {
            // 落とす
        } else {
            stage.push(ch);
        }
    }
    // \n{3,} -> \n\n
    let mut collapsed = String::with_capacity(stage.len());
    let mut run = 0;
    for ch in stage.chars() {
        if ch == '\n' {
            run += 1;
            if run <= 2 {
                collapsed.push(ch);
            }
        } else {
            run = 0;
            collapsed.push(ch);
        }
    }
    let cleaned = py_trim(&collapsed);
    if cleaned.chars().count() > MIQ_MAX_CHARS {
        let head = take_chars(cleaned, MIQ_MAX_CHARS - 1);
        format!("{}…", py_rstrip(&head))
    } else {
        cleaned.to_string()
    }
}

// ---------------------------------------------------------------------------
// meme.py 本体
// ---------------------------------------------------------------------------

/// meme の上下テキストを描画用に整える（`render_meme_png` の前段）。
///
/// 整形（miq_clean_text）→ 100字で切り詰め → 前後の空白を落とす。
/// 両方とも空なら Err（ValueError の文言そのまま）。
pub fn prepare_meme_texts(
    top_text: &str,
    bottom_text: &str,
) -> Result<(String, String), &'static str> {
    let top = py_trim(&take_chars(&miq_clean_text(top_text), MEME_MAX_TEXT)).to_string();
    let bottom = py_trim(&take_chars(&miq_clean_text(bottom_text), MEME_MAX_TEXT)).to_string();
    if top.is_empty() && bottom.is_empty() {
        return Err(ERR_NO_TEXT);
    }
    Ok((top, bottom))
}

/// モーダルの送信時チェック（生テキストの strip で両方空ならエラー）。
pub fn validate_modal_texts(top_text: &str, bottom_text: &str) -> Result<(), &'static str> {
    if py_trim(top_text).is_empty() && py_trim(bottom_text).is_empty() {
        return Err(ERR_NO_TEXT_MODAL);
    }
    Ok(())
}

/// 利用可能フォント1件（miq の `_miq_available_fonts` の要素）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEntry {
    pub key: String,
    pub label: String,
    pub path: Option<String>,
}

/// meme 用フォントの選択（`_meme_font_path`）。
///
/// `bold_file` は同梱の MPLUSRounded1c-Bold.ttf が存在すればそのパス。
/// 太字が無ければ delagothic → mplus → rocknroll → reggae の順に
/// ファイル名（小文字化し `_` を除いたもの）で探し、最後に先頭フォント。
pub fn meme_font_path(available: &[FontEntry], bold_file: Option<&str>) -> Option<String> {
    if let Some(bold) = bold_file {
        return Some(bold.to_string());
    }
    for needle in ["delagothic", "mplus", "rocknroll", "reggae"] {
        for entry in available {
            if let Some(path) = &entry.path {
                if path.is_empty() {
                    continue;
                }
                let name = std::path::Path::new(path)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if name.to_lowercase().replace('_', "").contains(needle) {
                    return Some(path.clone());
                }
            }
        }
    }
    available.first().and_then(|e| e.path.clone())
}

/// 添付1件（判定に使う部分だけ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemeAttachment {
    pub content_type: Option<String>,
    pub filename: String,
}

/// メッセージの添付から画像らしいものを1つ探し、その位置を返す
/// （`_meme_image_attachment`）。
pub fn meme_image_attachment_index(attachments: &[MemeAttachment]) -> Option<usize> {
    for (i, att) in attachments.iter().enumerate() {
        let content_type = att.content_type.as_deref().unwrap_or("").to_lowercase();
        if content_type.starts_with("image/") {
            return Some(i);
        }
        let filename = att.filename.to_lowercase();
        if MEME_IMAGE_EXTS.iter().any(|ext| filename.ends_with(ext)) {
            return Some(i);
        }
    }
    None
}

/// サーバーのファイルサイズ上限と meme 側上限の小さい方
/// （`MemeMixin._meme_size_limit`）。None や 0 は meme 側上限で置き換える。
pub fn meme_size_limit(guild_filesize_limit: Option<i64>) -> i64 {
    let limit = match guild_filesize_limit {
        Some(v) if v != 0 => v,
        _ => MEME_MAX_IMAGE_BYTES,
    };
    limit.min(MEME_MAX_IMAGE_BYTES)
}

/// meme のレイアウト数値（`render_meme_png` のサイズ計算部分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemeLayout {
    /// リサイズ後の幅・高さ。
    pub width: i64,
    pub height: i64,
    pub margin_x: i64,
    pub margin_y: i64,
    /// テキストの最大幅。
    pub max_text_width: i64,
    /// 上下帯の高さ。
    pub band_height: i64,
    /// フォントサイズの上限。
    pub max_font_size: i64,
}

/// ベース画像の寸法からレイアウトを計算する。
/// ピクセル数が上限を超えていれば Err（ValueError の文言そのまま）。
pub fn meme_layout(width: i64, height: i64) -> Result<MemeLayout, &'static str> {
    if width * height > MEME_MAX_PIXELS {
        return Err(ERR_TOO_MANY_PIXELS);
    }
    // 最大 MEME_MAX_EDGE に収め、小さい画像は最大2倍まで拡大
    let scale = (MEME_MAX_EDGE as f64 / width as f64).min(MEME_MAX_EDGE as f64 / height as f64);
    let (w, h) = if scale < 1.0 {
        (
            ((width as f64 * scale) as i64).max(1),
            ((height as f64 * scale) as i64).max(1),
        )
    } else if scale > 2.0 {
        (width * 2, height * 2)
    } else {
        (width, height)
    };
    let margin_x = (w as f64 * 0.04) as i64;
    let margin_x = margin_x.max(10);
    let margin_y = ((h as f64 * 0.03) as i64).max(8);
    Ok(MemeLayout {
        width: w,
        height: h,
        margin_x,
        margin_y,
        max_text_width: w - margin_x * 2,
        band_height: (h as f64 * 0.30) as i64,
        max_font_size: (w / 9).max(16),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_cases() {
        // Python 原本（miq.py _miq_clean_text、実 discord.py 使用）の実行結果
        assert_eq!(miq_clean_text("**太字** と _斜体_"), "太字 と 斜体");
        assert_eq!(
            miq_clean_text("カスタム <:emoji:123456> と <a:anim:789> 終わり"),
            "カスタム  と  終わり"
        );
        assert_eq!(
            miq_clean_text("タブ\tと\u{1}制御\n\n\n\n多すぎる改行"),
            "タブ と 制御\n\n多すぎる改行"
        );
        assert_eq!(miq_clean_text("ゼロ\u{200b}幅と\u{feff}BOM"), "ゼロ幅とBOM");
        assert_eq!(
            miq_clean_text("[リンク](https://example.com/a_b) は消える"),
            "は消える"
        );
        assert_eq!(
            miq_clean_text("https://example.com/a_b_c は残る"),
            "https://example.com/a_b_c は残る"
        );
        assert_eq!(miq_clean_text("  前後空白  "), "前後空白");
        assert_eq!(miq_clean_text(""), "");
        assert_eq!(miq_clean_text("10 * 5 = 50"), "10  5 = 50");
        let long = miq_clean_text(&"あ".repeat(450));
        assert_eq!(long.chars().count(), 400);
        assert!(long.ends_with('…'));
        assert_eq!(long.chars().filter(|c| *c == 'あ').count(), 399);
    }

    #[test]
    fn remove_markdown_cases() {
        // 実 discord.py 2.7.1 の remove_markdown の実行結果
        assert_eq!(
            remove_markdown("**太字** と _斜体_ と `code` と ~~消~~"),
            "太字 と 斜体 と code と 消"
        );
        assert_eq!(
            remove_markdown("[リンク](https://example.com/a_b) テスト"),
            " テスト"
        );
        assert_eq!(remove_markdown("> 引用行\n次の行"), "引用行\n次の行");
        assert_eq!(
            remove_markdown("# 見出し\n## 小見出し\n### 三\n#### 四"),
            " 見出し\n 小見出し\n 三\n# 四"
        );
        assert_eq!(remove_markdown("- リスト\n  - 入れ子"), " リスト\n 入れ子");
        assert_eq!(remove_markdown("a_b_c"), "abc");
        assert_eq!(
            remove_markdown("<https://example.com/x_y>"),
            "<https://example.com/x_y>"
        );
        assert_eq!(
            remove_markdown("||ネタバレ|| と ~~削除~~ と `code` と \\エスケープ"),
            "ネタバレ と 削除 と code と エスケープ"
        );
        assert_eq!(
            remove_markdown("行頭でない > 記号 # タグ"),
            "行頭でない > 記号 # タグ"
        );
        assert_eq!(remove_markdown(">> 二重引用\n>単独"), ">> 二重引用\n>単独");
        assert_eq!(remove_markdown("[a](b)だけ"), "だけ");
    }

    #[test]
    fn prepare_texts() {
        assert_eq!(
            prepare_meme_texts("**上**", "").unwrap(),
            ("上".to_string(), String::new())
        );
        assert_eq!(
            prepare_meme_texts("", "下だけ").unwrap(),
            (String::new(), "下だけ".to_string())
        );
        let (top, _) = prepare_meme_texts(&"あ".repeat(150), "x").unwrap();
        assert_eq!(top.chars().count(), 100);
        assert_eq!(
            prepare_meme_texts("", "").unwrap_err(),
            "上テキストと下テキストのどちらかは必要です"
        );
        assert_eq!(
            prepare_meme_texts("  ", "\t").unwrap_err(),
            "上テキストと下テキストのどちらかは必要です"
        );
        assert!(validate_modal_texts("x", "").is_ok());
        assert_eq!(
            validate_modal_texts(" ", "").unwrap_err(),
            "上テキストと下テキストのどちらかは入力してください。"
        );
    }

    fn fonts(list: &[(&str, Option<&str>)]) -> Vec<FontEntry> {
        list.iter()
            .map(|(key, path)| FontEntry {
                key: key.to_string(),
                label: key.to_string(),
                path: path.map(|p| p.to_string()),
            })
            .collect()
    }

    #[test]
    fn font_path_priority() {
        // 同梱太字があれば最優先（オラクル: 一時ディレクトリに実ファイルを作成して採取）
        let f = fonts(&[("a", Some("/fonts/Other.ttf"))]);
        assert_eq!(
            meme_font_path(&f, Some("/assets/MPLUSRounded1c-Bold.ttf")),
            Some("/assets/MPLUSRounded1c-Bold.ttf".to_string())
        );
        // delagothic が mplus より優先（リスト順ではなく針の順）
        let f = fonts(&[
            ("a", Some("/fonts/Other.ttf")),
            ("b", Some("/fonts/MPLUSRounded1c-Regular.ttf")),
            ("c", Some("/fonts/DelaGothicOne-Regular.ttf")),
        ]);
        assert_eq!(
            meme_font_path(&f, None),
            Some("/fonts/DelaGothicOne-Regular.ttf".to_string())
        );
        let f = fonts(&[
            ("a", Some("/fonts/Other.ttf")),
            ("b", Some("/fonts/RocknRollOne-Regular.ttf")),
        ]);
        assert_eq!(
            meme_font_path(&f, None),
            Some("/fonts/RocknRollOne-Regular.ttf".to_string())
        );
        // どれにも当たらなければ先頭フォント（path が None なら None）
        let f = fonts(&[("a", None)]);
        assert_eq!(meme_font_path(&f, None), None);
        assert_eq!(meme_font_path(&[], None), None);
        let f = fonts(&[("a", Some("/fonts/Other.ttf"))]);
        assert_eq!(
            meme_font_path(&f, None),
            Some("/fonts/Other.ttf".to_string())
        );
    }

    #[test]
    fn size_limit_cases() {
        assert_eq!(meme_size_limit(None), 8_388_608);
        assert_eq!(meme_size_limit(Some(0)), 8_388_608);
        assert_eq!(meme_size_limit(Some(4 * 1024 * 1024)), 4_194_304);
        assert_eq!(meme_size_limit(Some(100 * 1024 * 1024)), 8_388_608);
    }

    #[test]
    fn attachment_pick() {
        let atts = vec![
            MemeAttachment {
                content_type: None,
                filename: "photo.PNG".to_string(),
            },
            MemeAttachment {
                content_type: Some("image/jpeg".to_string()),
                filename: "x.bin".to_string(),
            },
            MemeAttachment {
                content_type: Some("text/plain".to_string()),
                filename: "a.txt".to_string(),
            },
            MemeAttachment {
                content_type: None,
                filename: "noext".to_string(),
            },
        ];
        assert_eq!(meme_image_attachment_index(&atts), Some(0)); // 拡張子で一致
        assert_eq!(meme_image_attachment_index(&atts[1..]), Some(0)); // content_type で一致
        assert_eq!(meme_image_attachment_index(&atts[2..]), None);
        assert_eq!(meme_image_attachment_index(&[]), None);
    }

    #[test]
    fn layout_cases() {
        // 縮小: 2400x1200 -> 1200x600
        let l = meme_layout(2400, 1200).unwrap();
        assert_eq!((l.width, l.height), (1200, 600));
        assert_eq!(l.margin_x, 48);
        assert_eq!(l.margin_y, 18);
        assert_eq!(l.max_text_width, 1200 - 96);
        assert_eq!(l.band_height, 180);
        assert_eq!(l.max_font_size, 133);
        // 拡大は2倍まで: 400x300 -> 800x600
        let l = meme_layout(400, 300).unwrap();
        assert_eq!((l.width, l.height), (800, 600));
        // 等倍: 1000x800
        let l = meme_layout(1000, 800).unwrap();
        assert_eq!((l.width, l.height), (1000, 800));
        assert_eq!(l.margin_x, 40);
        assert_eq!(l.margin_y, 24);
        assert_eq!(l.band_height, 240);
        assert_eq!(l.max_font_size, 111);
        // 小さい画像のマージン下限
        let l = meme_layout(100, 90).unwrap();
        assert_eq!((l.width, l.height), (200, 180));
        assert_eq!(l.margin_x, 10);
        assert_eq!(l.margin_y, 8);
        assert_eq!(l.max_font_size, 22);
        // ピクセル数超過
        assert_eq!(
            meme_layout(8000, 8000).unwrap_err(),
            "画像のピクセル数が大きすぎます"
        );
        assert!(meme_layout(6000, 10000).is_ok()); // ちょうど 60,000,000
    }
}
