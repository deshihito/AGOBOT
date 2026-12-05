//! カラオケ（原曲との歌詞一致採点）の純粋ロジック。
//!
//! 元: `core/vc/karaoke/common.py`（定数・歌詞整形）、
//! `core/vc/karaoke/dsp.py`（48k→16k 変換と採点）、
//! `core/vc/karaoke/sink.py`（発話蓄積の判定）、
//! `core/vc/karaoke/session.py`（1 曲分の状態）。
//!
//! 対象外: Discord 音声受信、Sarashina ASR の呼び出し、パネル描画、
//! 検索（core/search の実行）。採点の一致率は difflib の
//! SequenceMatcher.ratio() を再実装して一致させている（実測オラクルで確認）。
//! clean_text の `\w` 判定は Python 3.12（Unicode 15.0）の実測テーブルで
//! 全コードポイント一致させている（PYTHON_WORD_RANGES のコメント参照）。

/// 採点対象にする最小の音声長（バイト数、16kHz 16bit モノラル）。
pub const MIN_AUDIO_BYTES: usize = 9_600; // 0.3 秒
/// 1 回の発話として蓄積する最大長（バイト数）。
pub const MAX_UTTERANCE_BYTES: usize = 16_000 * 2 * 30; // 30 秒
/// 発話とみなす RMS の下限（int16 の振幅スケール）。
pub const UTTERANCE_RMS_THRESHOLD: f64 = 350.0;
/// 無音がこの秒数を超えたら発話を切り出す。
pub const UTTERANCE_SILENCE_GAP: f64 = 0.5;
/// カラオケ用の受信音量（増幅倍率）。
pub const KARAOKE_LISTEN_VOLUME: f64 = 2.0;
/// Sarashina ASR の言語指定。
pub const ASR_LANGUAGE: &str = "ja";

/// 歌詞の比較用にテキストを正規化する（dsp.py の clean_text）。
/// Python の `re.sub(r'[^\w\u3040-\u309F\u30A0-\u30FF\u4E00-\u9FFF]', '', text)`
/// そのもの。大文字小文字は変換しない（原本に lower() は無い）。
pub fn clean_text(text: &str) -> String {
    text.chars().filter(|&c| is_python_word_char(c)).collect()
}

/// clean_text が保持する文字か: Python の `\w` に一致するか、
/// 正規表現の明示範囲（ひらがな・カタカナ・CJK）に入るか。
fn is_python_word_char(c: char) -> bool {
    let cp = c as u32;
    // 明示範囲は \w の外側でも保持される。\w でないのに残るのは
    // U+3040・U+3097・U+3098（未割当）、U+3099・U+309A（Mn）、
    // U+309B・U+309C（Sk）、U+30A0・U+30FB（Po）。
    if matches!(cp, 0x3040..=0x309F | 0x30A0..=0x30FF | 0x4E00..=0x9FFF) {
        return true;
    }
    let idx = PYTHON_WORD_RANGES.partition_point(|&(lo, _)| lo <= cp);
    idx > 0 && cp <= PYTHON_WORD_RANGES[idx - 1].1
}

/// Python の正規表現 `\w`（Unicode モード、str パターン）が一致する
/// コードポイントの範囲表。Python 3.12.3 / unicodedata 15.0.0 で
/// 全コードポイント（サロゲート除く）を実測して生成し、全数検証済み。
/// 実測結果: カテゴリ L*・Nd・Nl・No の全域と '_'（U+005F）の和集合に
/// ちょうど一致する。結合文字（Mn/Mc/Me）、'_' 以外の連結句読点（Pc）、
/// ZWJ/ZWNJ（Cf）は \w に一致しない（Rust の char::is_alphanumeric は
/// Other_Alphabetic の結合文字を含むため、そのままでは一致しない）。
static PYTHON_WORD_RANGES: &[(u32, u32)] = &[
    (0x0030, 0x0039),
    (0x0041, 0x005A),
    (0x005F, 0x005F),
    (0x0061, 0x007A),
    (0x00AA, 0x00AA),
    (0x00B2, 0x00B3),
    (0x00B5, 0x00B5),
    (0x00B9, 0x00BA),
    (0x00BC, 0x00BE),
    (0x00C0, 0x00D6),
    (0x00D8, 0x00F6),
    (0x00F8, 0x02C1),
    (0x02C6, 0x02D1),
    (0x02E0, 0x02E4),
    (0x02EC, 0x02EC),
    (0x02EE, 0x02EE),
    (0x0370, 0x0374),
    (0x0376, 0x0377),
    (0x037A, 0x037D),
    (0x037F, 0x037F),
    (0x0386, 0x0386),
    (0x0388, 0x038A),
    (0x038C, 0x038C),
    (0x038E, 0x03A1),
    (0x03A3, 0x03F5),
    (0x03F7, 0x0481),
    (0x048A, 0x052F),
    (0x0531, 0x0556),
    (0x0559, 0x0559),
    (0x0560, 0x0588),
    (0x05D0, 0x05EA),
    (0x05EF, 0x05F2),
    (0x0620, 0x064A),
    (0x0660, 0x0669),
    (0x066E, 0x066F),
    (0x0671, 0x06D3),
    (0x06D5, 0x06D5),
    (0x06E5, 0x06E6),
    (0x06EE, 0x06FC),
    (0x06FF, 0x06FF),
    (0x0710, 0x0710),
    (0x0712, 0x072F),
    (0x074D, 0x07A5),
    (0x07B1, 0x07B1),
    (0x07C0, 0x07EA),
    (0x07F4, 0x07F5),
    (0x07FA, 0x07FA),
    (0x0800, 0x0815),
    (0x081A, 0x081A),
    (0x0824, 0x0824),
    (0x0828, 0x0828),
    (0x0840, 0x0858),
    (0x0860, 0x086A),
    (0x0870, 0x0887),
    (0x0889, 0x088E),
    (0x08A0, 0x08C9),
    (0x0904, 0x0939),
    (0x093D, 0x093D),
    (0x0950, 0x0950),
    (0x0958, 0x0961),
    (0x0966, 0x096F),
    (0x0971, 0x0980),
    (0x0985, 0x098C),
    (0x098F, 0x0990),
    (0x0993, 0x09A8),
    (0x09AA, 0x09B0),
    (0x09B2, 0x09B2),
    (0x09B6, 0x09B9),
    (0x09BD, 0x09BD),
    (0x09CE, 0x09CE),
    (0x09DC, 0x09DD),
    (0x09DF, 0x09E1),
    (0x09E6, 0x09F1),
    (0x09F4, 0x09F9),
    (0x09FC, 0x09FC),
    (0x0A05, 0x0A0A),
    (0x0A0F, 0x0A10),
    (0x0A13, 0x0A28),
    (0x0A2A, 0x0A30),
    (0x0A32, 0x0A33),
    (0x0A35, 0x0A36),
    (0x0A38, 0x0A39),
    (0x0A59, 0x0A5C),
    (0x0A5E, 0x0A5E),
    (0x0A66, 0x0A6F),
    (0x0A72, 0x0A74),
    (0x0A85, 0x0A8D),
    (0x0A8F, 0x0A91),
    (0x0A93, 0x0AA8),
    (0x0AAA, 0x0AB0),
    (0x0AB2, 0x0AB3),
    (0x0AB5, 0x0AB9),
    (0x0ABD, 0x0ABD),
    (0x0AD0, 0x0AD0),
    (0x0AE0, 0x0AE1),
    (0x0AE6, 0x0AEF),
    (0x0AF9, 0x0AF9),
    (0x0B05, 0x0B0C),
    (0x0B0F, 0x0B10),
    (0x0B13, 0x0B28),
    (0x0B2A, 0x0B30),
    (0x0B32, 0x0B33),
    (0x0B35, 0x0B39),
    (0x0B3D, 0x0B3D),
    (0x0B5C, 0x0B5D),
    (0x0B5F, 0x0B61),
    (0x0B66, 0x0B6F),
    (0x0B71, 0x0B77),
    (0x0B83, 0x0B83),
    (0x0B85, 0x0B8A),
    (0x0B8E, 0x0B90),
    (0x0B92, 0x0B95),
    (0x0B99, 0x0B9A),
    (0x0B9C, 0x0B9C),
    (0x0B9E, 0x0B9F),
    (0x0BA3, 0x0BA4),
    (0x0BA8, 0x0BAA),
    (0x0BAE, 0x0BB9),
    (0x0BD0, 0x0BD0),
    (0x0BE6, 0x0BF2),
    (0x0C05, 0x0C0C),
    (0x0C0E, 0x0C10),
    (0x0C12, 0x0C28),
    (0x0C2A, 0x0C39),
    (0x0C3D, 0x0C3D),
    (0x0C58, 0x0C5A),
    (0x0C5D, 0x0C5D),
    (0x0C60, 0x0C61),
    (0x0C66, 0x0C6F),
    (0x0C78, 0x0C7E),
    (0x0C80, 0x0C80),
    (0x0C85, 0x0C8C),
    (0x0C8E, 0x0C90),
    (0x0C92, 0x0CA8),
    (0x0CAA, 0x0CB3),
    (0x0CB5, 0x0CB9),
    (0x0CBD, 0x0CBD),
    (0x0CDD, 0x0CDE),
    (0x0CE0, 0x0CE1),
    (0x0CE6, 0x0CEF),
    (0x0CF1, 0x0CF2),
    (0x0D04, 0x0D0C),
    (0x0D0E, 0x0D10),
    (0x0D12, 0x0D3A),
    (0x0D3D, 0x0D3D),
    (0x0D4E, 0x0D4E),
    (0x0D54, 0x0D56),
    (0x0D58, 0x0D61),
    (0x0D66, 0x0D78),
    (0x0D7A, 0x0D7F),
    (0x0D85, 0x0D96),
    (0x0D9A, 0x0DB1),
    (0x0DB3, 0x0DBB),
    (0x0DBD, 0x0DBD),
    (0x0DC0, 0x0DC6),
    (0x0DE6, 0x0DEF),
    (0x0E01, 0x0E30),
    (0x0E32, 0x0E33),
    (0x0E40, 0x0E46),
    (0x0E50, 0x0E59),
    (0x0E81, 0x0E82),
    (0x0E84, 0x0E84),
    (0x0E86, 0x0E8A),
    (0x0E8C, 0x0EA3),
    (0x0EA5, 0x0EA5),
    (0x0EA7, 0x0EB0),
    (0x0EB2, 0x0EB3),
    (0x0EBD, 0x0EBD),
    (0x0EC0, 0x0EC4),
    (0x0EC6, 0x0EC6),
    (0x0ED0, 0x0ED9),
    (0x0EDC, 0x0EDF),
    (0x0F00, 0x0F00),
    (0x0F20, 0x0F33),
    (0x0F40, 0x0F47),
    (0x0F49, 0x0F6C),
    (0x0F88, 0x0F8C),
    (0x1000, 0x102A),
    (0x103F, 0x1049),
    (0x1050, 0x1055),
    (0x105A, 0x105D),
    (0x1061, 0x1061),
    (0x1065, 0x1066),
    (0x106E, 0x1070),
    (0x1075, 0x1081),
    (0x108E, 0x108E),
    (0x1090, 0x1099),
    (0x10A0, 0x10C5),
    (0x10C7, 0x10C7),
    (0x10CD, 0x10CD),
    (0x10D0, 0x10FA),
    (0x10FC, 0x1248),
    (0x124A, 0x124D),
    (0x1250, 0x1256),
    (0x1258, 0x1258),
    (0x125A, 0x125D),
    (0x1260, 0x1288),
    (0x128A, 0x128D),
    (0x1290, 0x12B0),
    (0x12B2, 0x12B5),
    (0x12B8, 0x12BE),
    (0x12C0, 0x12C0),
    (0x12C2, 0x12C5),
    (0x12C8, 0x12D6),
    (0x12D8, 0x1310),
    (0x1312, 0x1315),
    (0x1318, 0x135A),
    (0x1369, 0x137C),
    (0x1380, 0x138F),
    (0x13A0, 0x13F5),
    (0x13F8, 0x13FD),
    (0x1401, 0x166C),
    (0x166F, 0x167F),
    (0x1681, 0x169A),
    (0x16A0, 0x16EA),
    (0x16EE, 0x16F8),
    (0x1700, 0x1711),
    (0x171F, 0x1731),
    (0x1740, 0x1751),
    (0x1760, 0x176C),
    (0x176E, 0x1770),
    (0x1780, 0x17B3),
    (0x17D7, 0x17D7),
    (0x17DC, 0x17DC),
    (0x17E0, 0x17E9),
    (0x17F0, 0x17F9),
    (0x1810, 0x1819),
    (0x1820, 0x1878),
    (0x1880, 0x1884),
    (0x1887, 0x18A8),
    (0x18AA, 0x18AA),
    (0x18B0, 0x18F5),
    (0x1900, 0x191E),
    (0x1946, 0x196D),
    (0x1970, 0x1974),
    (0x1980, 0x19AB),
    (0x19B0, 0x19C9),
    (0x19D0, 0x19DA),
    (0x1A00, 0x1A16),
    (0x1A20, 0x1A54),
    (0x1A80, 0x1A89),
    (0x1A90, 0x1A99),
    (0x1AA7, 0x1AA7),
    (0x1B05, 0x1B33),
    (0x1B45, 0x1B4C),
    (0x1B50, 0x1B59),
    (0x1B83, 0x1BA0),
    (0x1BAE, 0x1BE5),
    (0x1C00, 0x1C23),
    (0x1C40, 0x1C49),
    (0x1C4D, 0x1C7D),
    (0x1C80, 0x1C88),
    (0x1C90, 0x1CBA),
    (0x1CBD, 0x1CBF),
    (0x1CE9, 0x1CEC),
    (0x1CEE, 0x1CF3),
    (0x1CF5, 0x1CF6),
    (0x1CFA, 0x1CFA),
    (0x1D00, 0x1DBF),
    (0x1E00, 0x1F15),
    (0x1F18, 0x1F1D),
    (0x1F20, 0x1F45),
    (0x1F48, 0x1F4D),
    (0x1F50, 0x1F57),
    (0x1F59, 0x1F59),
    (0x1F5B, 0x1F5B),
    (0x1F5D, 0x1F5D),
    (0x1F5F, 0x1F7D),
    (0x1F80, 0x1FB4),
    (0x1FB6, 0x1FBC),
    (0x1FBE, 0x1FBE),
    (0x1FC2, 0x1FC4),
    (0x1FC6, 0x1FCC),
    (0x1FD0, 0x1FD3),
    (0x1FD6, 0x1FDB),
    (0x1FE0, 0x1FEC),
    (0x1FF2, 0x1FF4),
    (0x1FF6, 0x1FFC),
    (0x2070, 0x2071),
    (0x2074, 0x2079),
    (0x207F, 0x2089),
    (0x2090, 0x209C),
    (0x2102, 0x2102),
    (0x2107, 0x2107),
    (0x210A, 0x2113),
    (0x2115, 0x2115),
    (0x2119, 0x211D),
    (0x2124, 0x2124),
    (0x2126, 0x2126),
    (0x2128, 0x2128),
    (0x212A, 0x212D),
    (0x212F, 0x2139),
    (0x213C, 0x213F),
    (0x2145, 0x2149),
    (0x214E, 0x214E),
    (0x2150, 0x2189),
    (0x2460, 0x249B),
    (0x24EA, 0x24FF),
    (0x2776, 0x2793),
    (0x2C00, 0x2CE4),
    (0x2CEB, 0x2CEE),
    (0x2CF2, 0x2CF3),
    (0x2CFD, 0x2CFD),
    (0x2D00, 0x2D25),
    (0x2D27, 0x2D27),
    (0x2D2D, 0x2D2D),
    (0x2D30, 0x2D67),
    (0x2D6F, 0x2D6F),
    (0x2D80, 0x2D96),
    (0x2DA0, 0x2DA6),
    (0x2DA8, 0x2DAE),
    (0x2DB0, 0x2DB6),
    (0x2DB8, 0x2DBE),
    (0x2DC0, 0x2DC6),
    (0x2DC8, 0x2DCE),
    (0x2DD0, 0x2DD6),
    (0x2DD8, 0x2DDE),
    (0x2E2F, 0x2E2F),
    (0x3005, 0x3007),
    (0x3021, 0x3029),
    (0x3031, 0x3035),
    (0x3038, 0x303C),
    (0x3041, 0x3096),
    (0x309D, 0x309F),
    (0x30A1, 0x30FA),
    (0x30FC, 0x30FF),
    (0x3105, 0x312F),
    (0x3131, 0x318E),
    (0x3192, 0x3195),
    (0x31A0, 0x31BF),
    (0x31F0, 0x31FF),
    (0x3220, 0x3229),
    (0x3248, 0x324F),
    (0x3251, 0x325F),
    (0x3280, 0x3289),
    (0x32B1, 0x32BF),
    (0x3400, 0x4DBF),
    (0x4E00, 0xA48C),
    (0xA4D0, 0xA4FD),
    (0xA500, 0xA60C),
    (0xA610, 0xA62B),
    (0xA640, 0xA66E),
    (0xA67F, 0xA69D),
    (0xA6A0, 0xA6EF),
    (0xA717, 0xA71F),
    (0xA722, 0xA788),
    (0xA78B, 0xA7CA),
    (0xA7D0, 0xA7D1),
    (0xA7D3, 0xA7D3),
    (0xA7D5, 0xA7D9),
    (0xA7F2, 0xA801),
    (0xA803, 0xA805),
    (0xA807, 0xA80A),
    (0xA80C, 0xA822),
    (0xA830, 0xA835),
    (0xA840, 0xA873),
    (0xA882, 0xA8B3),
    (0xA8D0, 0xA8D9),
    (0xA8F2, 0xA8F7),
    (0xA8FB, 0xA8FB),
    (0xA8FD, 0xA8FE),
    (0xA900, 0xA925),
    (0xA930, 0xA946),
    (0xA960, 0xA97C),
    (0xA984, 0xA9B2),
    (0xA9CF, 0xA9D9),
    (0xA9E0, 0xA9E4),
    (0xA9E6, 0xA9FE),
    (0xAA00, 0xAA28),
    (0xAA40, 0xAA42),
    (0xAA44, 0xAA4B),
    (0xAA50, 0xAA59),
    (0xAA60, 0xAA76),
    (0xAA7A, 0xAA7A),
    (0xAA7E, 0xAAAF),
    (0xAAB1, 0xAAB1),
    (0xAAB5, 0xAAB6),
    (0xAAB9, 0xAABD),
    (0xAAC0, 0xAAC0),
    (0xAAC2, 0xAAC2),
    (0xAADB, 0xAADD),
    (0xAAE0, 0xAAEA),
    (0xAAF2, 0xAAF4),
    (0xAB01, 0xAB06),
    (0xAB09, 0xAB0E),
    (0xAB11, 0xAB16),
    (0xAB20, 0xAB26),
    (0xAB28, 0xAB2E),
    (0xAB30, 0xAB5A),
    (0xAB5C, 0xAB69),
    (0xAB70, 0xABE2),
    (0xABF0, 0xABF9),
    (0xAC00, 0xD7A3),
    (0xD7B0, 0xD7C6),
    (0xD7CB, 0xD7FB),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0xFB00, 0xFB06),
    (0xFB13, 0xFB17),
    (0xFB1D, 0xFB1D),
    (0xFB1F, 0xFB28),
    (0xFB2A, 0xFB36),
    (0xFB38, 0xFB3C),
    (0xFB3E, 0xFB3E),
    (0xFB40, 0xFB41),
    (0xFB43, 0xFB44),
    (0xFB46, 0xFBB1),
    (0xFBD3, 0xFD3D),
    (0xFD50, 0xFD8F),
    (0xFD92, 0xFDC7),
    (0xFDF0, 0xFDFB),
    (0xFE70, 0xFE74),
    (0xFE76, 0xFEFC),
    (0xFF10, 0xFF19),
    (0xFF21, 0xFF3A),
    (0xFF41, 0xFF5A),
    (0xFF66, 0xFFBE),
    (0xFFC2, 0xFFC7),
    (0xFFCA, 0xFFCF),
    (0xFFD2, 0xFFD7),
    (0xFFDA, 0xFFDC),
    (0x10000, 0x1000B),
    (0x1000D, 0x10026),
    (0x10028, 0x1003A),
    (0x1003C, 0x1003D),
    (0x1003F, 0x1004D),
    (0x10050, 0x1005D),
    (0x10080, 0x100FA),
    (0x10107, 0x10133),
    (0x10140, 0x10178),
    (0x1018A, 0x1018B),
    (0x10280, 0x1029C),
    (0x102A0, 0x102D0),
    (0x102E1, 0x102FB),
    (0x10300, 0x10323),
    (0x1032D, 0x1034A),
    (0x10350, 0x10375),
    (0x10380, 0x1039D),
    (0x103A0, 0x103C3),
    (0x103C8, 0x103CF),
    (0x103D1, 0x103D5),
    (0x10400, 0x1049D),
    (0x104A0, 0x104A9),
    (0x104B0, 0x104D3),
    (0x104D8, 0x104FB),
    (0x10500, 0x10527),
    (0x10530, 0x10563),
    (0x10570, 0x1057A),
    (0x1057C, 0x1058A),
    (0x1058C, 0x10592),
    (0x10594, 0x10595),
    (0x10597, 0x105A1),
    (0x105A3, 0x105B1),
    (0x105B3, 0x105B9),
    (0x105BB, 0x105BC),
    (0x10600, 0x10736),
    (0x10740, 0x10755),
    (0x10760, 0x10767),
    (0x10780, 0x10785),
    (0x10787, 0x107B0),
    (0x107B2, 0x107BA),
    (0x10800, 0x10805),
    (0x10808, 0x10808),
    (0x1080A, 0x10835),
    (0x10837, 0x10838),
    (0x1083C, 0x1083C),
    (0x1083F, 0x10855),
    (0x10858, 0x10876),
    (0x10879, 0x1089E),
    (0x108A7, 0x108AF),
    (0x108E0, 0x108F2),
    (0x108F4, 0x108F5),
    (0x108FB, 0x1091B),
    (0x10920, 0x10939),
    (0x10980, 0x109B7),
    (0x109BC, 0x109CF),
    (0x109D2, 0x10A00),
    (0x10A10, 0x10A13),
    (0x10A15, 0x10A17),
    (0x10A19, 0x10A35),
    (0x10A40, 0x10A48),
    (0x10A60, 0x10A7E),
    (0x10A80, 0x10A9F),
    (0x10AC0, 0x10AC7),
    (0x10AC9, 0x10AE4),
    (0x10AEB, 0x10AEF),
    (0x10B00, 0x10B35),
    (0x10B40, 0x10B55),
    (0x10B58, 0x10B72),
    (0x10B78, 0x10B91),
    (0x10BA9, 0x10BAF),
    (0x10C00, 0x10C48),
    (0x10C80, 0x10CB2),
    (0x10CC0, 0x10CF2),
    (0x10CFA, 0x10D23),
    (0x10D30, 0x10D39),
    (0x10E60, 0x10E7E),
    (0x10E80, 0x10EA9),
    (0x10EB0, 0x10EB1),
    (0x10F00, 0x10F27),
    (0x10F30, 0x10F45),
    (0x10F51, 0x10F54),
    (0x10F70, 0x10F81),
    (0x10FB0, 0x10FCB),
    (0x10FE0, 0x10FF6),
    (0x11003, 0x11037),
    (0x11052, 0x1106F),
    (0x11071, 0x11072),
    (0x11075, 0x11075),
    (0x11083, 0x110AF),
    (0x110D0, 0x110E8),
    (0x110F0, 0x110F9),
    (0x11103, 0x11126),
    (0x11136, 0x1113F),
    (0x11144, 0x11144),
    (0x11147, 0x11147),
    (0x11150, 0x11172),
    (0x11176, 0x11176),
    (0x11183, 0x111B2),
    (0x111C1, 0x111C4),
    (0x111D0, 0x111DA),
    (0x111DC, 0x111DC),
    (0x111E1, 0x111F4),
    (0x11200, 0x11211),
    (0x11213, 0x1122B),
    (0x1123F, 0x11240),
    (0x11280, 0x11286),
    (0x11288, 0x11288),
    (0x1128A, 0x1128D),
    (0x1128F, 0x1129D),
    (0x1129F, 0x112A8),
    (0x112B0, 0x112DE),
    (0x112F0, 0x112F9),
    (0x11305, 0x1130C),
    (0x1130F, 0x11310),
    (0x11313, 0x11328),
    (0x1132A, 0x11330),
    (0x11332, 0x11333),
    (0x11335, 0x11339),
    (0x1133D, 0x1133D),
    (0x11350, 0x11350),
    (0x1135D, 0x11361),
    (0x11400, 0x11434),
    (0x11447, 0x1144A),
    (0x11450, 0x11459),
    (0x1145F, 0x11461),
    (0x11480, 0x114AF),
    (0x114C4, 0x114C5),
    (0x114C7, 0x114C7),
    (0x114D0, 0x114D9),
    (0x11580, 0x115AE),
    (0x115D8, 0x115DB),
    (0x11600, 0x1162F),
    (0x11644, 0x11644),
    (0x11650, 0x11659),
    (0x11680, 0x116AA),
    (0x116B8, 0x116B8),
    (0x116C0, 0x116C9),
    (0x11700, 0x1171A),
    (0x11730, 0x1173B),
    (0x11740, 0x11746),
    (0x11800, 0x1182B),
    (0x118A0, 0x118F2),
    (0x118FF, 0x11906),
    (0x11909, 0x11909),
    (0x1190C, 0x11913),
    (0x11915, 0x11916),
    (0x11918, 0x1192F),
    (0x1193F, 0x1193F),
    (0x11941, 0x11941),
    (0x11950, 0x11959),
    (0x119A0, 0x119A7),
    (0x119AA, 0x119D0),
    (0x119E1, 0x119E1),
    (0x119E3, 0x119E3),
    (0x11A00, 0x11A00),
    (0x11A0B, 0x11A32),
    (0x11A3A, 0x11A3A),
    (0x11A50, 0x11A50),
    (0x11A5C, 0x11A89),
    (0x11A9D, 0x11A9D),
    (0x11AB0, 0x11AF8),
    (0x11C00, 0x11C08),
    (0x11C0A, 0x11C2E),
    (0x11C40, 0x11C40),
    (0x11C50, 0x11C6C),
    (0x11C72, 0x11C8F),
    (0x11D00, 0x11D06),
    (0x11D08, 0x11D09),
    (0x11D0B, 0x11D30),
    (0x11D46, 0x11D46),
    (0x11D50, 0x11D59),
    (0x11D60, 0x11D65),
    (0x11D67, 0x11D68),
    (0x11D6A, 0x11D89),
    (0x11D98, 0x11D98),
    (0x11DA0, 0x11DA9),
    (0x11EE0, 0x11EF2),
    (0x11F02, 0x11F02),
    (0x11F04, 0x11F10),
    (0x11F12, 0x11F33),
    (0x11F50, 0x11F59),
    (0x11FB0, 0x11FB0),
    (0x11FC0, 0x11FD4),
    (0x12000, 0x12399),
    (0x12400, 0x1246E),
    (0x12480, 0x12543),
    (0x12F90, 0x12FF0),
    (0x13000, 0x1342F),
    (0x13441, 0x13446),
    (0x14400, 0x14646),
    (0x16800, 0x16A38),
    (0x16A40, 0x16A5E),
    (0x16A60, 0x16A69),
    (0x16A70, 0x16ABE),
    (0x16AC0, 0x16AC9),
    (0x16AD0, 0x16AED),
    (0x16B00, 0x16B2F),
    (0x16B40, 0x16B43),
    (0x16B50, 0x16B59),
    (0x16B5B, 0x16B61),
    (0x16B63, 0x16B77),
    (0x16B7D, 0x16B8F),
    (0x16E40, 0x16E96),
    (0x16F00, 0x16F4A),
    (0x16F50, 0x16F50),
    (0x16F93, 0x16F9F),
    (0x16FE0, 0x16FE1),
    (0x16FE3, 0x16FE3),
    (0x17000, 0x187F7),
    (0x18800, 0x18CD5),
    (0x18D00, 0x18D08),
    (0x1AFF0, 0x1AFF3),
    (0x1AFF5, 0x1AFFB),
    (0x1AFFD, 0x1AFFE),
    (0x1B000, 0x1B122),
    (0x1B132, 0x1B132),
    (0x1B150, 0x1B152),
    (0x1B155, 0x1B155),
    (0x1B164, 0x1B167),
    (0x1B170, 0x1B2FB),
    (0x1BC00, 0x1BC6A),
    (0x1BC70, 0x1BC7C),
    (0x1BC80, 0x1BC88),
    (0x1BC90, 0x1BC99),
    (0x1D2C0, 0x1D2D3),
    (0x1D2E0, 0x1D2F3),
    (0x1D360, 0x1D378),
    (0x1D400, 0x1D454),
    (0x1D456, 0x1D49C),
    (0x1D49E, 0x1D49F),
    (0x1D4A2, 0x1D4A2),
    (0x1D4A5, 0x1D4A6),
    (0x1D4A9, 0x1D4AC),
    (0x1D4AE, 0x1D4B9),
    (0x1D4BB, 0x1D4BB),
    (0x1D4BD, 0x1D4C3),
    (0x1D4C5, 0x1D505),
    (0x1D507, 0x1D50A),
    (0x1D50D, 0x1D514),
    (0x1D516, 0x1D51C),
    (0x1D51E, 0x1D539),
    (0x1D53B, 0x1D53E),
    (0x1D540, 0x1D544),
    (0x1D546, 0x1D546),
    (0x1D54A, 0x1D550),
    (0x1D552, 0x1D6A5),
    (0x1D6A8, 0x1D6C0),
    (0x1D6C2, 0x1D6DA),
    (0x1D6DC, 0x1D6FA),
    (0x1D6FC, 0x1D714),
    (0x1D716, 0x1D734),
    (0x1D736, 0x1D74E),
    (0x1D750, 0x1D76E),
    (0x1D770, 0x1D788),
    (0x1D78A, 0x1D7A8),
    (0x1D7AA, 0x1D7C2),
    (0x1D7C4, 0x1D7CB),
    (0x1D7CE, 0x1D7FF),
    (0x1DF00, 0x1DF1E),
    (0x1DF25, 0x1DF2A),
    (0x1E030, 0x1E06D),
    (0x1E100, 0x1E12C),
    (0x1E137, 0x1E13D),
    (0x1E140, 0x1E149),
    (0x1E14E, 0x1E14E),
    (0x1E290, 0x1E2AD),
    (0x1E2C0, 0x1E2EB),
    (0x1E2F0, 0x1E2F9),
    (0x1E4D0, 0x1E4EB),
    (0x1E4F0, 0x1E4F9),
    (0x1E7E0, 0x1E7E6),
    (0x1E7E8, 0x1E7EB),
    (0x1E7ED, 0x1E7EE),
    (0x1E7F0, 0x1E7FE),
    (0x1E800, 0x1E8C4),
    (0x1E8C7, 0x1E8CF),
    (0x1E900, 0x1E943),
    (0x1E94B, 0x1E94B),
    (0x1E950, 0x1E959),
    (0x1EC71, 0x1ECAB),
    (0x1ECAD, 0x1ECAF),
    (0x1ECB1, 0x1ECB4),
    (0x1ED01, 0x1ED2D),
    (0x1ED2F, 0x1ED3D),
    (0x1EE00, 0x1EE03),
    (0x1EE05, 0x1EE1F),
    (0x1EE21, 0x1EE22),
    (0x1EE24, 0x1EE24),
    (0x1EE27, 0x1EE27),
    (0x1EE29, 0x1EE32),
    (0x1EE34, 0x1EE37),
    (0x1EE39, 0x1EE39),
    (0x1EE3B, 0x1EE3B),
    (0x1EE42, 0x1EE42),
    (0x1EE47, 0x1EE47),
    (0x1EE49, 0x1EE49),
    (0x1EE4B, 0x1EE4B),
    (0x1EE4D, 0x1EE4F),
    (0x1EE51, 0x1EE52),
    (0x1EE54, 0x1EE54),
    (0x1EE57, 0x1EE57),
    (0x1EE59, 0x1EE59),
    (0x1EE5B, 0x1EE5B),
    (0x1EE5D, 0x1EE5D),
    (0x1EE5F, 0x1EE5F),
    (0x1EE61, 0x1EE62),
    (0x1EE64, 0x1EE64),
    (0x1EE67, 0x1EE6A),
    (0x1EE6C, 0x1EE72),
    (0x1EE74, 0x1EE77),
    (0x1EE79, 0x1EE7C),
    (0x1EE7E, 0x1EE7E),
    (0x1EE80, 0x1EE89),
    (0x1EE8B, 0x1EE9B),
    (0x1EEA1, 0x1EEA3),
    (0x1EEA5, 0x1EEA9),
    (0x1EEAB, 0x1EEBB),
    (0x1F100, 0x1F10C),
    (0x1FBF0, 0x1FBF9),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2B739),
    (0x2B740, 0x2B81D),
    (0x2B820, 0x2CEA1),
    (0x2CEB0, 0x2EBE0),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A),
    (0x31350, 0x323AF),
];

/// 48kHz ステレオ PCM を 16kHz モノラル int16 に落とす（dsp.py）。
/// チャンネル平均は float64 で行い、3 サンプルおきに拾い、
/// 変換は切り捨て（numpy の astype(int16) 相当）。
pub fn resample_48k_to_16k(data: &[u8]) -> Vec<i16> {
    let frames = data.len() / 4;
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let l = i16::from_le_bytes([data[i * 4], data[i * 4 + 1]]) as f64;
        let r = i16::from_le_bytes([data[i * 4 + 2], data[i * 4 + 3]]) as f64;
        mono.push((l + r) / 2.0);
    }
    let mut out = Vec::with_capacity(frames / 3 + 1);
    let mut i = 0;
    while i < mono.len() {
        out.push(mono[i] as i16);
        i += 3;
    }
    out
}

/// PCM の RMS（sink.py の _frame_rms）。numpy の float32 積算を再現するため
/// 二乗平均は f64 で求め、平方根だけ f32 の精度に落とす。
pub fn frame_rms(data: &[u8]) -> f64 {
    let n = data.len() / 2;
    if n == 0 {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    for i in 0..n {
        let v = i16::from_le_bytes([data[i * 2], data[i * 2 + 1]]) as f64;
        sum_sq += v * v;
    }
    ((sum_sq / n as f64).sqrt() as f32) as f64
}

/// 採点結果（dsp.py の score_lyrics の戻り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct KaraokeScore {
    /// 0.0..=100.0 のスコア（小数 1 桁）。
    pub score: f64,
    /// 順位コメント（🥇PERFECT など）。
    pub label: String,
}

/// 認識テキストと原曲歌詞の一致率で採点する（dsp.py の score_lyrics）。
/// 一致率は difflib の SequenceMatcher.ratio()（autojunk 有効）と同じ。
pub fn score_lyrics(recognized: &str, original: &str) -> KaraokeScore {
    let recognized_clean = clean_text(recognized);
    let original_clean = clean_text(original);
    if recognized_clean.is_empty() || original_clean.is_empty() {
        return KaraokeScore {
            score: 0.0,
            label: "🥉KEEP TRYING".to_string(),
        };
    }
    let ratio = sequence_matcher_ratio(&recognized_clean, &original_clean);
    let score = round1(ratio * 100.0);
    let label = if score >= 85.0 {
        "🥇PERFECT"
    } else if score >= 60.0 {
        "🥈GOOD"
    } else {
        "🥉KEEP TRYING"
    };
    KaraokeScore {
        score,
        label: label.to_string(),
    }
}

/// Python の round(x, 1)（銀行丸め）。
fn round1(x: f64) -> f64 {
    (x * 10.0).round_ties_even() / 10.0
}

/// 発話蓄積の 1 チャンク分の判定結果（sink.py の feed の意味論）。
#[derive(Debug, Clone, PartialEq)]
pub enum UtteranceEvent {
    /// まだ蓄積中。
    Accumulating,
    /// 無音が続いたので発話を切り出した（16kHz 化した音声バイト列）。
    Utterance(Vec<u8>),
    /// 蓄積が上限に達したので即時切り出した。
    Overflow(Vec<u8>),
}

/// 発話の蓄積状態（sink.py の _UserBuf 相当）。時刻は引数で注入する。
#[derive(Debug, Default)]
pub struct UtteranceBuffer {
    chunks: Vec<u8>,
    in_speech: bool,
    last_voice_at: f64,
}

impl UtteranceBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 蓄積中かどうか。
    pub fn is_active(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// 20ms フレームを 1 つ与える。切り出しが起きたらイベントを返す。
    pub fn feed(&mut self, pcm48: &[u8], now: f64) -> Option<UtteranceEvent> {
        let rms = frame_rms(pcm48);
        if rms > UTTERANCE_RMS_THRESHOLD {
            self.chunks.extend_from_slice(pcm48);
            self.in_speech = true;
            self.last_voice_at = now;
        } else if self.in_speech {
            self.chunks.extend_from_slice(pcm48);
            if now - self.last_voice_at > UTTERANCE_SILENCE_GAP {
                let drained = std::mem::take(&mut self.chunks);
                self.in_speech = false;
                return Some(UtteranceEvent::Utterance(pcm16_bytes(&drained)));
            }
        }
        if self.chunks.len() > MAX_UTTERANCE_BYTES * 3 {
            let drained = std::mem::take(&mut self.chunks);
            self.in_speech = false;
            return Some(UtteranceEvent::Overflow(pcm16_bytes(&drained)));
        }
        Some(UtteranceEvent::Accumulating)
    }

    /// 蓄積を破棄する。
    pub fn reset(&mut self) {
        self.chunks.clear();
        self.in_speech = false;
    }
}

fn pcm16_bytes(pcm48: &[u8]) -> Vec<u8> {
    resample_48k_to_16k(pcm48)
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// 切り出した発話が ASR に回す長さかどうか（sink.py の長さゲート）。
pub fn is_recognizable(audio16: &[u8]) -> bool {
    audio16.len() > MIN_AUDIO_BYTES
}

/// カラオケ 1 曲分のセッション状態（session.py の KaraokeSession の
/// スコア管理部）。経過時間は time.monotonic の差分を呼び出し側が渡す。
#[derive(Debug, Clone)]
pub struct KaraokeSessionState {
    pub guild_id: u64,
    pub user_id: u64,
    pub title: String,
    pub lyrics: String,
    /// 歌い終わった行数。
    pub sung_lines: usize,
    /// 行ごとのスコア。
    pub line_scores: Vec<f64>,
}

impl KaraokeSessionState {
    pub fn new(guild_id: u64, user_id: u64, title: &str, lyrics: &str) -> Self {
        KaraokeSessionState {
            guild_id,
            user_id,
            title: title.to_string(),
            lyrics: lyrics.to_string(),
            sung_lines: 0,
            line_scores: Vec::new(),
        }
    }

    /// 1 行分のスコアを加える。
    pub fn add_line_score(&mut self, score: f64) {
        self.line_scores.push(score);
        self.sung_lines += 1;
    }

    /// 全行の平均スコア（行が無ければ 0.0）。
    pub fn average_score(&self) -> f64 {
        if self.line_scores.is_empty() {
            return 0.0;
        }
        self.line_scores.iter().sum::<f64>() / self.line_scores.len() as f64
    }
}

// ------------------------------------------------- difflib SequenceMatcher
/// difflib の SequenceMatcher.ratio() の再実装。
/// b の要素頻度で junk（autojunk: 要素数が全体の 1% 超かつ長さ 200 以上で
/// 人気要素を一致候補から外す）を決め、最長一致ブロックを再帰的に数える。
pub fn sequence_matcher_ratio(a: &str, b: &str) -> f64 {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let matcher = SequenceMatcher::new(&a_chars, &b_chars);
    matcher.ratio()
}

struct SequenceMatcher<'a> {
    a: &'a [char],
    b: &'a [char],
    b2j: std::collections::HashMap<char, Vec<usize>>,
}

impl<'a> SequenceMatcher<'a> {
    fn new(a: &'a [char], b: &'a [char]) -> Self {
        let mut b2j: std::collections::HashMap<char, Vec<usize>> = Default::default();
        for (i, &c) in b.iter().enumerate() {
            b2j.entry(c).or_default().push(i);
        }
        // autojunk: len(b) >= 200 のとき、出現数が len/100+1 以上の要素を外す
        if b.len() >= 200 {
            let ntest = b.len() / 100 + 1;
            let popular: Vec<char> = b2j
                .iter()
                .filter(|(_, idxs)| idxs.len() > ntest)
                .map(|(c, _)| *c)
                .collect();
            for c in popular {
                b2j.remove(&c);
            }
        }
        SequenceMatcher { a, b, b2j }
    }

    fn ratio(&self) -> f64 {
        let total = self.a.len() + self.b.len();
        if total == 0 {
            return 1.0;
        }
        2.0 * self.matching_len(0, self.a.len(), 0, self.b.len()) as f64 / total as f64
    }

    /// [alo, ahi) × [blo, bhi) の最長一致ブロック長を再帰的に合計する
    /// （difflib の get_matching_blocks の合計長）。
    fn matching_len(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> usize {
        let (bi, bj, size) = self.longest_match(alo, ahi, blo, bhi);
        if size == 0 {
            return 0;
        }
        let left = if alo < bi && blo < bj {
            self.matching_len(alo, bi, blo, bj)
        } else {
            0
        };
        let right = if bi + size < ahi && bj + size < bhi {
            self.matching_len(bi + size, ahi, bj + size, bhi)
        } else {
            0
        };
        size + left + right
    }

    /// difflib の find_longest_match。同点は a 側・b 側とも小さい方。
    /// b2j から外された popular 要素は、見つけた一致の前後を同じ文字で
    /// 伸ばす拡張フェーズで拾われる（difflib の仕様）。
    fn longest_match(
        &self,
        alo: usize,
        ahi: usize,
        blo: usize,
        bhi: usize,
    ) -> (usize, usize, usize) {
        let mut best_i = alo;
        let mut best_j = blo;
        let mut best_size = 0usize;
        // j2len: 前の行で「a[i-1] と b[j] で終わる一致長」
        let mut j2len: std::collections::HashMap<usize, usize> = Default::default();
        for i in alo..ahi {
            let mut new_j2len: std::collections::HashMap<usize, usize> = Default::default();
            if let Some(indices) = self.b2j.get(&self.a[i]) {
                for &j in indices {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j2len.get(&(j.wrapping_sub(1))).copied().unwrap_or(0) + 1;
                    new_j2len.insert(j, k);
                    if k > best_size {
                        best_i = i + 1 - k;
                        best_j = j + 1 - k;
                        best_size = k;
                    }
                }
            }
            j2len = new_j2len;
        }
        // junk は使わない（isjunk=None）ので、popular を含む全要素で拡張する
        while best_i > alo && best_j > blo && self.a[best_i - 1] == self.b[best_j - 1] {
            best_size += 1;
            best_i -= 1;
            best_j -= 1;
        }
        while best_i + best_size < ahi
            && best_j + best_size < bhi
            && self.a[best_i + best_size] == self.b[best_j + best_size]
        {
            best_size += 1;
        }
        (best_i, best_j, best_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_bytes(samples: &[(i16, i16)]) -> Vec<u8> {
        samples
            .iter()
            .flat_map(|(l, r)| [l.to_le_bytes(), r.to_le_bytes()].concat())
            .collect()
    }

    #[test]
    fn clean_text_cases() {
        // Python 原本 clean_text のオラクル（Python 3.12.3 で生成。
        // 日本語・記号・結合文字・各国文字・未割当コードポイントを含む）
        let cases = [
            ("Hello, World!", "HelloWorld"),
            (" アイウエオ! かきくけこ。", "アイウエオかきくけこ"),
            ("a_b-c", "a_bc"),
            ("🎤カラオケ🎶", "カラオケ"),
            ("１２３abc", "１２３abc"),
            ("", ""),
            ("カタカナと漢字とひらがな", "カタカナと漢字とひらがな"),
            ("ABCエービーシーXYZ", "ABCエービーシーXYZ"),
            ("e\u{301} cafe\u{301}", "ecafe"),
            ("か\u{3099}き\u{309a}", "か\u{3099}き\u{309a}"),
            ("゛゜単独ダクテン", "゛゜単独ダクテン"),
            ("中・間・の・点", "中・間・の・点"),
            ("カタカナ゠゠とー長音", "カタカナ゠゠とー長音"),
            ("\u{3040}未割当ひらがな範囲", "\u{3040}未割当ひらがな範囲"),
            ("\u{3097}\u{3098}未割当", "\u{3097}\u{3098}未割当"),
            ("a‿b＿c⁀d", "abcd"),
            ("a\u{200d}b\u{200c}c", "abc"),
            (
                "द\u{947}वन\u{93e}गर\u{940}ह\u{93f}न\u{94d}द\u{940}",
                "दवनगरहनद",
            ),
            ("ש\u{5b8}\u{5c1}לו\u{5b9}ם", "שלום"),
            ("abc\u{fe0f}\u{fe0e}", "abc"),
            ("1\u{fe0f}\u{20e3}", "1"),
            ("①②²³½ローマⅧⅲ", "①②²³½ローマⅧⅲ"),
            ("٣٤٥アラビア数字६७८", "٣٤٥アラビア数字६७८"),
            ("한국어한국말", "한국어한국말"),
            ("ภาษาไทยสว\u{e31}สด\u{e35}", "ภาษาไทยสวสด"),
            ("ｱｲｳ半角カナﾞﾟ", "ｱｲｳ半角カナﾞﾟ"),
            ("々ヶヵヰヱヲン", "々ヶヵヰヱヲン"),
            ("😀🎤絵文字のみ🎶", "絵文字のみ"),
            ("Ωμέγα Ελληνικά", "ΩμέγαΕλληνικά"),
            ("Привет Русский", "ПриветРусский"),
            ("tab\u{9}改行\u{a}空白 除去", "tab改行空白除去"),
            ("ﬀ合字と①", "ﬀ合字と①"),
            ("𠮷野家𠮷", "𠮷野家𠮷"),
        ];
        for (input, want) in cases {
            assert_eq!(clean_text(input), want, "{input}");
        }
    }

    #[test]
    fn resample_cases() {
        // 6 フレーム（12 サンプル）→ 2 サンプル
        let mut samples = Vec::new();
        for i in 0..6i16 {
            samples.push((i * 100, i * 100));
        }
        assert_eq!(resample_48k_to_16k(&frame_bytes(&samples)), vec![0, 300]);
        // ステレオ平均と切り捨て（平均 -0.5 → 0）
        let odd = frame_bytes(&[(-1, 0), (0, 0), (0, 0)]);
        assert_eq!(resample_48k_to_16k(&odd), vec![0]);
        // 末尾の端数バイトは捨てる
        let mut data = frame_bytes(&[(100, 100)]);
        data.push(0xFF);
        assert_eq!(resample_48k_to_16k(&data), vec![100]);
        assert_eq!(resample_48k_to_16k(&[]), Vec::<i16>::new());
    }

    #[test]
    fn score_cases() {
        // Python 原本のオラクル（difflib ratio）
        let same = score_lyrics("あいうえお", "あいうえお");
        assert_eq!(same.score, 100.0);
        assert_eq!(same.label, "🥇PERFECT");
        let diff = score_lyrics("abcdefg", "abcxefg");
        assert_eq!(diff.score, 85.7);
        assert_eq!(diff.label, "🥇PERFECT");
        let zero = score_lyrics("", "lyrics");
        assert_eq!(zero.score, 0.0);
        assert_eq!(zero.label, "🥉KEEP TRYING");
        let mid = score_lyrics("あいうえおかきくけこ", "あいうえおさしすせそ");
        assert_eq!(mid.score, 50.0);
        assert_eq!(mid.label, "🥉KEEP TRYING");
        // autojunk が効く長文でも原本と一致（オラクル採取値）
        let long_a = "あ".repeat(150) + "いうえお" + &"か".repeat(100);
        let long_b = "あ".repeat(150) + "きくけこ" + &"か".repeat(100);
        assert_eq!(score_lyrics(&long_a, &long_b).score, 59.1);
    }

    #[test]
    fn utterance_buffer_flow() {
        let loud = frame_bytes(&[(2000, 2000); 480]);
        let quiet = frame_bytes(&[(10, 10); 480]);
        assert!(frame_rms(&loud) > UTTERANCE_RMS_THRESHOLD);
        assert!(frame_rms(&quiet) < UTTERANCE_RMS_THRESHOLD);
        let mut buf = UtteranceBuffer::new();
        // 静かなフレームだけでは何も起きない
        assert_eq!(buf.feed(&quiet, 0.0), Some(UtteranceEvent::Accumulating));
        // 大きな声 → 蓄積
        assert_eq!(buf.feed(&loud, 0.02), Some(UtteranceEvent::Accumulating));
        assert!(buf.is_active());
        // 無音 0.5 秒超で切り出し（48k 3840 バイト → 16k 640 バイト）
        match buf.feed(&quiet, 0.02 + UTTERANCE_SILENCE_GAP + 0.01) {
            Some(UtteranceEvent::Utterance(audio)) => {
                assert_eq!(audio.len(), 640);
                assert!(!is_recognizable(&audio)); // 9600 バイト以下は ASR 対象外
            }
            other => panic!("expected utterance, got {other:?}"),
        }
        assert!(!buf.is_active());
        buf.reset();
    }

    #[test]
    fn session_average() {
        let mut s = KaraokeSessionState::new(1, 2, "title", "lyrics");
        assert_eq!(s.average_score(), 0.0);
        s.add_line_score(80.0);
        s.add_line_score(100.0);
        assert_eq!(s.sung_lines, 2);
        assert_eq!(s.average_score(), 90.0);
    }
}
