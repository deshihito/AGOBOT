//! LINE風の入力解釈と、アゴ合成・日時整形などの純粋部品。
//!
//! 元: core/general/miq/miq_line.py の
//!     _miq_line_split_segments / _miq_line_entry_atoms /
//!     _miq_line_wrap_atoms / _miq_line_fit_media / _miq_line_time_str /
//!     apply_ago_overlay の抽選・幾何 / MIQ_AGO_RARE_RATE、
//!     core/general/miq/miq.py の _miq_sticker_renderable /
//!     _miq_is_image_attachment / _miq_line_message_has_media、
//!     core/general/miq/miq_styles.py の _miq_date_str、
//!     core/general/miq/miq_ui.py の miq_output_can_manage。
//!
//! 画像そのもの (PIL.Image) は扱わず、カスタム絵文字の画像は
//! 呼び出し側が採番した不透明な ID で参照する。

use super::text::{clean_text, split_units, UnitMetrics};

// ------------------------------------------------------------
// 日時整形 (JST)
// ------------------------------------------------------------

/// 時刻入力。Python 版は datetime を受けるため、UTC 付き (aware) と
/// タイムゾーン無し (naive = JST とみなす) を区別する。
/// 値はいずれも Unix 秒 (naive は JST の壁時計をそのまま秒にしたもの)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeInput {
    /// tzinfo 付き datetime (Unix 秒)。
    Aware(i64),
    /// tzinfo 無し datetime (JST の壁時計として解釈)。
    NaiveJst(i64),
}

const JST_OFFSET: i64 = 9 * 3600;

/// 日数 → (年, 月, 日) (Howard Hinnant の civil_from_days)。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_of(input: TimeInput) -> i64 {
    match input {
        TimeInput::Aware(e) => (e + JST_OFFSET).div_euclid(86_400),
        TimeInput::NaiveJst(e) => e.div_euclid(86_400),
    }
}

/// 対象メッセージの作成日を JST で YYYY.MM.DD にする (_miq_date_str)。
/// created が None なら現在時刻 (now_epoch, UTC の Unix 秒) の日付。
pub fn date_str(created: Option<TimeInput>, now_epoch: i64) -> String {
    let days = match created {
        Some(input) => days_of(input),
        None => (now_epoch + JST_OFFSET).div_euclid(86_400),
    };
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}.{m:02}.{d:02}")
}

/// created_at を JST の HH:MM にする (_miq_line_time_str)。
/// None なら空文字。
pub fn line_time_str(created: Option<TimeInput>) -> String {
    let secs = match created {
        None => return String::new(),
        Some(TimeInput::Aware(e)) => (e + JST_OFFSET).rem_euclid(86_400),
        Some(TimeInput::NaiveJst(e)) => e.rem_euclid(86_400),
    };
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

// ------------------------------------------------------------
// メディア判定 (miq.py)
// ------------------------------------------------------------

/// スタンプが画像として描ける形式か (PNG/APNG/GIF)。Lottie (JSON) は対象外。
/// format_type の値 (enum の .value または数値そのもの) を渡す。
pub fn sticker_renderable(format_value: Option<i64>) -> bool {
    matches!(format_value, Some(1) | Some(2) | Some(4))
}

/// 添付が画像か (content_type 優先、無ければ拡張子で判定)。
pub fn is_image_attachment(content_type: Option<&str>, filename: &str) -> bool {
    let ct = content_type.unwrap_or("").to_lowercase();
    if ct.starts_with("image/") {
        return true;
    }
    let fname = filename.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"]
        .iter()
        .any(|ext| fname.ends_with(ext))
}

/// カスタム絵文字トークン `<(a?):(\w+):(\d+)>` を含むか
/// (_MIQ_CUSTOM_EMOJI_TOKEN.search 相当。画像の取得可否は無関係)。
fn has_custom_emoji_token(content: &str) -> bool {
    let chars: Vec<char> = content.chars().collect();
    (0..chars.len()).any(|i| chars[i] == '<' && match_emoji_token(&chars, i).is_some())
}

/// LINE風で「テキストが無くても生成できる」メディア
/// (画像/スタンプ/絵文字) があるか (_miq_line_message_has_media)。
pub fn line_message_has_media(
    attachments: &[(Option<&str>, &str)],
    sticker_formats: &[Option<i64>],
    content: &str,
) -> bool {
    if attachments
        .iter()
        .any(|(ct, name)| is_image_attachment(*ct, name))
    {
        return true;
    }
    if sticker_formats.iter().any(|f| sticker_renderable(*f)) {
        return true;
    }
    has_custom_emoji_token(content)
}

/// MIQメッセージを操作できるのは、MIQした人 (requester) と
/// MIQされた人 (対象メッセージの著者) だけ (miq_output_can_manage)。
pub fn output_can_manage(
    user_id: Option<i64>,
    requester_id: Option<i64>,
    target_author_id: Option<i64>,
) -> bool {
    user_id.is_some() && (user_id == requester_id || user_id == target_author_id)
}

// ------------------------------------------------------------
// セグメント分割 (miq_line.py _miq_line_split_segments)
// ------------------------------------------------------------

/// テキスト/カスタム絵文字のセグメント。
/// 絵文字の画像は不透明 ID で参照する。split_segments では
/// 取得できなかった絵文字は ":name:" のテキストセグメントに
/// フォールバックする (Python 版どおり)。
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Text(String),
    Emoji { name: String, image: Option<u64> },
}

/// 生の content をテキスト/カスタム絵文字のセグメント列に切り分ける。
/// image_for は絵文字 ID から画像 ID を引く関数 (None = 取得失敗)。
pub fn split_segments(raw: &str, image_for: &dyn Fn(i64) -> Option<u64>) -> Vec<Segment> {
    let chars: Vec<char> = raw.chars().collect();
    let n = chars.len();
    let mut segments = Vec::new();
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < n {
        if chars[i] == '<' {
            if let Some((name, id_digits, len)) = match_emoji_token(&chars, i) {
                if i > pos {
                    segments.push(Segment::Text(slice_chars(&chars, pos, i)));
                }
                let image = id_digits.parse::<i64>().ok().and_then(image_for);
                match image {
                    Some(img) => segments.push(Segment::Emoji {
                        name,
                        image: Some(img),
                    }),
                    None => segments.push(Segment::Text(format!(":{name}:"))),
                }
                i += len;
                pos = i;
                continue;
            }
        }
        i += 1;
    }
    if pos < n {
        segments.push(Segment::Text(slice_chars(&chars, pos, n)));
    }
    segments
}

fn slice_chars(chars: &[char], from: usize, to: usize) -> String {
    chars[from..to].iter().collect()
}

/// `<(a?):(\w+):(\d+)>` にマッチしたら (名前, ID文字列, 文字数) を返す。
fn match_emoji_token(chars: &[char], start: usize) -> Option<(String, String, usize)> {
    let n = chars.len();
    let mut i = start + 1; // '<' の次
    if chars.get(i) == Some(&'a') {
        i += 1;
    }
    if chars.get(i) != Some(&':') {
        return None;
    }
    i += 1;
    let name_start = i;
    while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    if i == name_start || chars.get(i) != Some(&':') {
        return None;
    }
    let name: String = chars[name_start..i].iter().collect();
    i += 1;
    let id_start = i;
    while i < n && chars[i].is_numeric() {
        i += 1;
    }
    if i == id_start || chars.get(i) != Some(&'>') {
        return None;
    }
    let id: String = chars[id_start..i].iter().collect();
    Some((name, id, i + 1 - start))
}

// ------------------------------------------------------------
// LINE風の原子 (miq_line.py _miq_line_entry_atoms / _miq_line_wrap_atoms)
// ------------------------------------------------------------

/// LINE風の本文原子。
#[derive(Debug, Clone, PartialEq)]
pub enum Atom {
    /// 通常の1単位 (文字)。
    Text(String),
    /// Unicode 絵文字の単位。
    UnicodeEmoji(String),
    /// カスタム絵文字 (画像 ID)。
    CustomEmoji(u64),
    /// 改行。
    Newline,
}

/// 原子の計測インターフェース (Python 版の _miq_line_atom_width)。
/// サイズやフォントは実装側が保持する。
pub trait AtomMetrics {
    fn atom_width(&self, atom: &Atom) -> f64;
}

/// エントリ本文を原子列にする (_miq_line_entry_atoms)。
/// segments があれば (空でなければ) それを優先し、無ければ text から作る。
/// テキスト片は片ごとに clean_text され、単位に割られる。
pub fn entry_atoms(
    segments: Option<&[Segment]>,
    text: &str,
    metrics: &dyn UnitMetrics,
) -> Vec<Atom> {
    enum Piece {
        Text(String),
        Custom(u64),
    }
    let mut pieces: Vec<Piece> = Vec::new();
    match segments {
        Some(segs) if !segs.is_empty() => {
            for seg in segs {
                match seg {
                    Segment::Text(t) => pieces.push(Piece::Text(t.clone())),
                    Segment::Emoji {
                        image: Some(id), ..
                    } => pieces.push(Piece::Custom(*id)),
                    Segment::Emoji { name, image: None } => {
                        let label = if name.is_empty() { "emoji" } else { name };
                        pieces.push(Piece::Text(format!(":{label}:")));
                    }
                }
            }
        }
        _ => pieces.push(Piece::Text(text.to_string())),
    }
    let mut atoms = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Custom(id) => atoms.push(Atom::CustomEmoji(id)),
            Piece::Text(t) => {
                for unit in split_units(&clean_text(Some(&t))) {
                    if unit == "\n" {
                        atoms.push(Atom::Newline);
                    } else if metrics.is_emoji(&unit) {
                        atoms.push(Atom::UnicodeEmoji(unit));
                    } else {
                        atoms.push(Atom::Text(unit));
                    }
                }
            }
        }
    }
    atoms
}

/// 原子列を max_w で折り返す (_miq_line_wrap_atoms)。
/// 戻り値は [[(原子, 幅), ...], ...]。改行原子は行を確定し、
/// 空行もそのまま残る (wrap_units と違いフィルタしない)。
pub fn wrap_atoms(atoms: &[Atom], max_w: f64, metrics: &dyn AtomMetrics) -> Vec<Vec<(Atom, f64)>> {
    let mut lines: Vec<Vec<(Atom, f64)>> = Vec::new();
    let mut line: Vec<(Atom, f64)> = Vec::new();
    let mut line_w = 0.0f64;
    for atom in atoms {
        if *atom == Atom::Newline {
            lines.push(std::mem::take(&mut line));
            line_w = 0.0;
            continue;
        }
        let w = metrics.atom_width(atom);
        if !line.is_empty() && line_w + w > max_w {
            lines.push(std::mem::take(&mut line));
            line_w = 0.0;
        }
        line.push((atom.clone(), w));
        line_w += w;
    }
    lines.push(line);
    lines
}

/// メディア画像の表示サイズ (幅, 高さ) を上限と全体スケールから決める
/// (_miq_line_fit_media)。
pub fn fit_media(img_w: i64, img_h: i64, max_w: i64, max_h: i64, scale: f64) -> (i64, i64) {
    let mut w = max_w.min(img_w) as f64;
    let mut h = img_h as f64 * w / img_w.max(1) as f64;
    if h > max_h as f64 {
        w = (w * max_h as f64 / h) as i64 as f64;
        h = max_h as f64;
    }
    (((w * scale) as i64).max(1), ((h * scale) as i64).max(1))
}

// ------------------------------------------------------------
// アゴ合成 (miq_line.py apply_ago_overlay の抽選と幾何)
// ------------------------------------------------------------

/// アゴが出現する確率 (隠し要素。利用者向け文言には出さない)。
pub const MIQ_AGO_RARE_RATE: f64 = 0.02;

/// アゴを出す隅。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgoCorner {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

/// アゴ合成の配置 (左側の隅では mirror=true で内側を向かせる)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgoGeometry {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub mirror: bool,
}

/// 抽選に当たったか。force=true で抽選を経ず必ず合成する
/// (テスト・確認用)。roll は [0, 1) の一様乱数。
/// アセットが無い/読めない場合は呼び出し側が合成を諦める。
pub fn ago_should_apply(roll: f64, force: bool) -> bool {
    force || roll < MIQ_AGO_RARE_RATE
}

/// アゴ画像の配置を計算する。scale は元画像幅に対する比率、
/// over は隅からのはみ出し率。
pub fn ago_geometry(
    base_w: i64,
    base_h: i64,
    ago_w: i64,
    ago_h: i64,
    scale: f64,
    corner: AgoCorner,
    over: f64,
) -> AgoGeometry {
    let tw = ((base_w as f64 * scale) as i64).max(24);
    let th = ((ago_h as f64 * tw as f64 / ago_w as f64) as i64).max(1);
    let (left, bottom) = match corner {
        AgoCorner::BottomLeft => (true, true),
        AgoCorner::BottomRight => (false, true),
        AgoCorner::TopLeft => (true, false),
        AgoCorner::TopRight => (false, false),
    };
    let x = if left {
        -((tw as f64 * over) as i64)
    } else {
        base_w - tw + (tw as f64 * over) as i64
    };
    let y = if bottom {
        base_h - th + (th as f64 * over) as i64
    } else {
        -((th as f64 * over) as i64)
    };
    AgoGeometry {
        x,
        y,
        w: tw,
        h: th,
        mirror: left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::miq::text::unit_bases;

    /// (年, 月, 日, 時, 分) → Unix 秒 (days_from_civil の逆変換で組み立てる)。
    fn epoch_utc(y: i64, m: u32, d: u32, hh: i64, mm: i64) -> i64 {
        let y_adj = if m <= 2 { y - 1 } else { y };
        let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
        let yoe = y_adj - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        days * 86_400 + hh * 3600 + mm * 60
    }

    #[test]
    fn date_and_time_match_python() {
        // オラクル: _miq_date_str / _miq_line_time_str の実測
        assert_eq!(
            date_str(Some(TimeInput::Aware(epoch_utc(2026, 12, 4, 0, 30))), 0),
            "2026.12.04"
        );
        assert_eq!(
            date_str(Some(TimeInput::Aware(epoch_utc(2026, 12, 3, 16, 0))), 0),
            "2026.12.04"
        );
        // naive は JST の壁時計そのまま
        let naive = epoch_utc(2026, 1, 2, 3, 4);
        assert_eq!(date_str(Some(TimeInput::NaiveJst(naive)), 0), "2026.01.02");
        assert_eq!(
            date_str(Some(TimeInput::Aware(epoch_utc(2025, 2, 28, 15, 0))), 0),
            "2025.03.01"
        );
        assert_eq!(
            date_str(Some(TimeInput::Aware(epoch_utc(2024, 2, 28, 16, 0))), 0),
            "2024.02.29"
        );
        // None は現在時刻 (JST)
        let now = epoch_utc(2026, 12, 3, 16, 0);
        assert_eq!(date_str(None, now), "2026.12.04");

        assert_eq!(line_time_str(None), "");
        assert_eq!(
            line_time_str(Some(TimeInput::Aware(epoch_utc(2026, 12, 4, 0, 30)))),
            "09:30"
        );
        let jst_wall = epoch_utc(2026, 12, 4, 23, 5);
        assert_eq!(line_time_str(Some(TimeInput::NaiveJst(jst_wall))), "23:05");
        let naive = epoch_utc(2026, 12, 4, 9, 7);
        assert_eq!(line_time_str(Some(TimeInput::NaiveJst(naive))), "09:07");
    }

    #[test]
    fn media_predicates_match_python() {
        // オラクル: _miq_is_image_attachment / _miq_sticker_renderable の実測
        assert!(is_image_attachment(Some("image/png"), "x.bin"));
        assert!(!is_image_attachment(Some("video/mp4"), "x.mp4"));
        assert!(is_image_attachment(None, "photo.JPG"));
        assert!(is_image_attachment(
            Some("application/octet-stream"),
            "a.webp"
        ));
        assert!(!is_image_attachment(None, "doc.txt"));
        assert!(is_image_attachment(Some("IMAGE/GIF"), ""));
        assert!(sticker_renderable(Some(1)));
        assert!(sticker_renderable(Some(2)));
        assert!(!sticker_renderable(Some(3)));
        assert!(sticker_renderable(Some(4)));
        assert!(!sticker_renderable(None));
        // メディア有無の合成
        assert!(line_message_has_media(&[], &[], "<:x:123>"));
        assert!(!line_message_has_media(&[], &[], "ただの文"));
        assert!(line_message_has_media(&[(None, "a.png")], &[], ""));
        assert!(line_message_has_media(&[], &[Some(2)], ""));
        // 操作権限
        assert!(output_can_manage(Some(1), Some(1), Some(2)));
        assert!(output_can_manage(Some(2), Some(1), Some(2)));
        assert!(!output_can_manage(Some(3), Some(1), Some(2)));
        assert!(!output_can_manage(None, Some(1), Some(2)));
        assert!(output_can_manage(Some(1), Some(1), None));
        assert!(output_can_manage(Some(5), None, Some(5)));
    }

    #[test]
    fn split_segments_matches_python() {
        // オラクル: _miq_line_split_segments の実測
        let none = |_: i64| None;
        assert_eq!(
            split_segments("こんにちは", &none),
            vec![Segment::Text("こんにちは".into())]
        );
        let some111 = |id: i64| if id == 111 { Some(7) } else { None };
        assert_eq!(
            split_segments("<:wave:111> やあ", &some111),
            vec![
                Segment::Emoji {
                    name: "wave".into(),
                    image: Some(7)
                },
                Segment::Text(" やあ".into()),
            ]
        );
        // 取得できない絵文字は :name: テキストに落ちる
        assert_eq!(
            split_segments("<a:spin:222> 回る", &none),
            vec![
                Segment::Text(":spin:".into()),
                Segment::Text(" 回る".into()),
            ]
        );
        let mixed = |id: i64| if id == 333 { Some(9) } else { None };
        assert_eq!(
            split_segments("前 <:a:333> 中 <:b:444> 後", &mixed),
            vec![
                Segment::Text("前 ".into()),
                Segment::Emoji {
                    name: "a".into(),
                    image: Some(9)
                },
                Segment::Text(" 中 ".into()),
                Segment::Text(":b:".into()),
                Segment::Text(" 後".into()),
            ]
        );
        // トークン風でも正規表現に合わないものは通常テキスト
        assert_eq!(
            split_segments("< :not:1> 偽物", &none),
            vec![Segment::Text("< :not:1> 偽物".into())]
        );
        assert!(split_segments("", &none).is_empty());
    }

    struct FakeMetrics;
    impl UnitMetrics for FakeMetrics {
        fn unit_width(&self, unit: &str) -> f64 {
            unit_bases(unit).chars().count() as f64 * 10.0
        }
        fn text_width(&self, text: &str) -> f64 {
            text.chars().count() as f64 * 10.0
        }
        fn is_emoji(&self, unit: &str) -> bool {
            unit == "😀"
        }
    }

    struct FakeAtomMetrics;
    impl AtomMetrics for FakeAtomMetrics {
        fn atom_width(&self, atom: &Atom) -> f64 {
            match atom {
                Atom::Text(u) | Atom::UnicodeEmoji(u) => {
                    unit_bases(u).chars().count() as f64 * 10.0
                }
                Atom::CustomEmoji(_) => 10.0,
                Atom::Newline => 0.0,
            }
        }
    }

    #[test]
    fn entry_atoms_and_wrap() {
        let fm = FakeMetrics;
        // text 経路: clean_text 後に単位化され、改行は Newline 原子になる
        let atoms = entry_atoms(None, "ab\nc😀", &fm);
        assert_eq!(
            atoms,
            vec![
                Atom::Text("a".into()),
                Atom::Text("b".into()),
                Atom::Newline,
                Atom::Text("c".into()),
                Atom::UnicodeEmoji("😀".into()),
            ]
        );
        // segments 経路: カスタム絵文字はそのまま原子になり、テキスト片は単位化
        let segs = vec![
            Segment::Text("やあ".into()),
            Segment::Emoji {
                name: "wave".into(),
                image: Some(3),
            },
        ];
        let atoms = entry_atoms(Some(&segs), "使われない", &fm);
        assert_eq!(
            atoms,
            vec![
                Atom::Text("や".into()),
                Atom::Text("あ".into()),
                Atom::CustomEmoji(3),
            ]
        );
        // 折り返し: 改行で確定し、空行も残る
        let am = FakeAtomMetrics;
        let atoms = vec![
            Atom::Text("あ".into()),
            Atom::Text("い".into()),
            Atom::Newline,
            Atom::Newline,
            Atom::Text("う".into()),
        ];
        let lines = wrap_atoms(&atoms, 100.0, &am);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].len(), 2);
        assert!(lines[1].is_empty());
        assert_eq!(lines[2].len(), 1);
        // 幅超過で折る
        let atoms = vec![Atom::Text("あ".into()); 3];
        let lines = wrap_atoms(&atoms, 25.0, &am);
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn fit_media_geometry() {
        // _miq_line_fit_media の数式どおり
        assert_eq!(fit_media(800, 600, 400, 300, 1.0), (400, 300));
        assert_eq!(fit_media(200, 100, 400, 300, 1.0), (200, 100));
        assert_eq!(fit_media(800, 1200, 400, 300, 1.0), (200, 300));
        assert_eq!(fit_media(800, 600, 400, 300, 0.5), (200, 150));
        assert_eq!(fit_media(1, 1, 400, 300, 1.0), (1, 1));
    }

    #[test]
    fn ago_geometry_matches_python() {
        // オラクル: apply_ago_overlay の実測 bbox から逆算した配置
        assert!(ago_should_apply(0.019, false));
        assert!(!ago_should_apply(0.02, false));
        assert!(ago_should_apply(0.5, true));
        assert_eq!(
            ago_geometry(1200, 675, 200, 100, 0.3, AgoCorner::BottomRight, 0.3),
            AgoGeometry {
                x: 948,
                y: 549,
                w: 360,
                h: 180,
                mirror: false
            }
        );
        assert_eq!(
            ago_geometry(1200, 675, 200, 100, 0.3, AgoCorner::BottomLeft, 0.3),
            AgoGeometry {
                x: -108,
                y: 549,
                w: 360,
                h: 180,
                mirror: true
            }
        );
        assert_eq!(
            ago_geometry(1200, 675, 200, 100, 0.25, AgoCorner::TopRight, 0.22),
            AgoGeometry {
                x: 966,
                y: -33,
                w: 300,
                h: 150,
                mirror: false
            }
        );
        assert_eq!(
            ago_geometry(1200, 675, 200, 100, 0.35, AgoCorner::TopLeft, 0.38),
            AgoGeometry {
                x: -159,
                y: -79,
                w: 420,
                h: 210,
                mirror: true
            }
        );
    }
}
