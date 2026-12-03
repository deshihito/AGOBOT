//! 54字の物語の純ロジック部分（文字数判定・配置）。
//! 元: core/general/story54.py
//!
//! 画像描画（原稿用紙風 PNG）とモーダル配線は対象外。ここでは正規化・
//! 字数判定・フィードバック文面・マス目配置のみを移植する。
//! 文字数は、改行と前後の空白を取り除いた上で残りの全文字
//! （句読点・記号・スペース含む）を各1字として数える。

/// 必要な字数（54字ぴったり）。
pub const REQUIRED: usize = 54;
/// マス目の行数（縦）。
pub const ROWS: usize = 9;
/// マス目の列数（横）。
pub const COLS: usize = 6;
/// 画像キャンバスの一辺（描画側の定数、参考値）。
pub const CANVAS: usize = 1080;

/// モーダルのタイトル。
pub const MODAL_TITLE: &str = "54字の物語";
/// 入力欄のラベル。
pub const INPUT_LABEL: &str = "文章（54字ぴったり）";
/// 入力欄の最大長。
pub const INPUT_MAX_LENGTH: usize = 200;
/// 入力欄のプレースホルダ。
pub const PLACEHOLDER: &str = "この村では、来訪者一人を神に捧げますが今なら期間限定でもう一人！\
何と手数料は村が負担！詳しくは明日の朝刊で！";

/// 縦書きでマスの右上に置く句読点（参考画像の体裁）。
pub const PUNCT_TOP_RIGHT: [char; 2] = ['、', '。'];

/// 改行をすべて取り除き、前後の空白を落とす（中の空白は1字として残す）。
pub fn normalize_text(text: &str) -> String {
    text.replace(['\r', '\n'], "").trim().to_string()
}

/// 54字判定に使う正規化後の文字数（コードポイント単位）。
pub fn char_count(text: &str) -> usize {
    normalize_text(text).chars().count()
}

/// 54字ぴったりか。
pub fn is_exact(text: &str) -> bool {
    char_count(text) == REQUIRED
}

/// 字数が合わない場合のエラー文面（Python 版の ValueError メッセージ）。
pub fn length_error_message(count: usize) -> String {
    format!("54字ぴったりではありません（{count}字）")
}

/// モーダル送信時のフィードバック文面。54字ぴったりなら None。
/// 不足: 「いまN字です。あとM字で54字になります。」
/// 超過: 「いまN字です。M字多いです。」
pub fn count_feedback(count: usize) -> Option<String> {
    if count == REQUIRED {
        None
    } else if count < REQUIRED {
        Some(format!(
            "いま{count}字です。あと{}字で54字になります。",
            REQUIRED - count
        ))
    } else {
        Some(format!(
            "いま{count}字です。{}字多いです。",
            count - REQUIRED
        ))
    }
}

/// 文字 index のマス位置 (列, 行) を返す。
/// 列 = index // 9（右端が0列目、左へ進む）、行 = index % 9（上から下）。
pub fn cell_of(index: usize) -> (usize, usize) {
    (index / ROWS, index % ROWS)
}

/// その文字が右上配置の句読点か。
pub fn is_top_right_punct(ch: char) -> bool {
    PUNCT_TOP_RIGHT.contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact_text() -> String {
        "あ".repeat(54)
    }

    #[test]
    fn constants_match_python() {
        assert_eq!(REQUIRED, 54);
        assert_eq!(ROWS, 9);
        assert_eq!(COLS, 6);
        assert_eq!(ROWS * COLS, REQUIRED);
        assert_eq!(MODAL_TITLE, "54字の物語");
        assert_eq!(INPUT_LABEL, "文章（54字ぴったり）");
        assert_eq!(INPUT_MAX_LENGTH, 200);
        assert_eq!(char_count(PLACEHOLDER), 54);
    }

    #[test]
    fn normalize_removes_newlines_and_trims() {
        assert_eq!(normalize_text("  あい\nうえお\r\n  "), "あいうえお");
        assert_eq!(normalize_text(""), "");
        // 中の空白は残る
        assert_eq!(normalize_text("あ い"), "あ い");
    }

    #[test]
    fn char_count_rules() {
        assert_eq!(char_count(&exact_text()), 54);
        assert!(is_exact(&exact_text()));
        // 改行・前後空白は数えない
        assert!(is_exact(&format!("\n  {} \n", "あ".repeat(54))));
        // 句読点・中のスペースも1字として数える（前後の空白は落ちる）
        assert_eq!(char_count("、 。"), 3);
        assert_eq!(char_count("、。 "), 2);
        assert!(!is_exact("短い"));
    }

    #[test]
    fn length_error_message_text() {
        assert_eq!(
            length_error_message(53),
            "54字ぴったりではありません（53字）"
        );
        assert_eq!(
            length_error_message(60),
            "54字ぴったりではありません（60字）"
        );
    }

    #[test]
    fn count_feedback_texts() {
        assert_eq!(count_feedback(54), None);
        assert_eq!(
            count_feedback(50),
            Some("いま50字です。あと4字で54字になります。".to_string())
        );
        assert_eq!(
            count_feedback(57),
            Some("いま57字です。3字多いです。".to_string())
        );
        assert_eq!(
            count_feedback(0),
            Some("いま0字です。あと54字で54字になります。".to_string())
        );
    }

    #[test]
    fn cell_positions() {
        assert_eq!(cell_of(0), (0, 0));
        assert_eq!(cell_of(8), (0, 8));
        assert_eq!(cell_of(9), (1, 0));
        assert_eq!(cell_of(53), (5, 8));
    }

    #[test]
    fn punct_top_right_set() {
        assert!(is_top_right_punct('、'));
        assert!(is_top_right_punct('。'));
        assert!(!is_top_right_punct('！'));
        assert!(!is_top_right_punct('あ'));
    }
}
