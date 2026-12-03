//! ランダム通話の開始カード画像のレイアウト計算（描画以外）。
//! 元: core/vc/match_image.py の定数 / _fit_font のサイズ決定 /
//! _circle_icon の頭文字決定 / render_match_card の配置 /
//! fetch_guild_icon_bytes の URL 判定
//!
//! 対象外: Pillow による実際の描画・PNG 化、アイコンの HTTP 取得。
//!
//! Python 版との差分:
//! - フォントの実測は計測クロージャで注入する（描画側の責務）。

pub const CARD_W: i32 = 920;
pub const CARD_H: i32 = 400;
pub const BG: (u8, u8, u8) = (248, 249, 252);
pub const INK: (u8, u8, u8) = (32, 34, 42);
pub const SUB: (u8, u8, u8) = (105, 112, 125);
pub const ACCENT: (u8, u8, u8) = (37, 99, 235);
pub const ACCENT2: (u8, u8, u8) = (16, 163, 127);

pub const TITLE: &str = "ランダム通話";
pub const SUBTITLE: &str = "通話を開始しました";
pub const TITLE_FONT_SIZE: i32 = 44;
pub const SUBTITLE_FONT_SIZE: i32 = 22;
pub const COUNT_FONT_SIZE: i32 = 20;

pub const ICON_SIZE: i32 = 168;
/// 両サーバーのアイコン中心。
pub const CENTERS: [(i32, i32); 2] = [(215, 215), (705, 215)];
/// プレースホルダの色（左 = ACCENT、右 = ACCENT2）。
pub const SIDE_COLORS: [(u8, u8, u8); 2] = [ACCENT, ACCENT2];
/// 名前フォントの開始サイズ・最小サイズ・最大幅。
pub const NAME_FONT_START: i32 = 30;
pub const NAME_FONT_MIN: i32 = 16;
pub const NAME_MAX_WIDTH: i32 = 360;

/// 名前が収まるフォントサイズを決める（_fit_font）。
/// `measure(size)` はそのサイズで描いたときのテキスト幅を返す。
/// start から 2 ずつ下げ、min_size に達したら min_size を返す。
pub fn fit_font_size(
    measure: impl Fn(i32) -> i32,
    start: i32,
    min_size: i32,
    max_width: i32,
) -> i32 {
    let mut size = start;
    while size > min_size {
        if measure(size) <= max_width {
            return size;
        }
        size -= 2;
    }
    min_size
}

/// アイコンが無いサーバーのプレースホルダに出す頭文字。
/// 名前が空なら "?"。
pub fn placeholder_initial(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

/// プレースホルダの頭文字フォントサイズ（アイコン寸法の 0.52 倍）。
pub fn placeholder_font_size(icon_size: i32) -> i32 {
    (icon_size as f64 * 0.52) as i32
}

/// アイコンの貼り付け位置（左上）。
pub fn icon_origin(center: (i32, i32)) -> (i32, i32) {
    (center.0 - ICON_SIZE / 2, center.1 - ICON_SIZE / 2)
}

/// 名前テキストの y 座標。
pub fn name_y(center_y: i32) -> i32 {
    center_y + ICON_SIZE / 2 + 14
}

/// 参加人数テキストの y 座標。
pub fn count_y(center_y: i32) -> i32 {
    center_y + ICON_SIZE / 2 + 56
}

/// 参加人数の文面。
pub fn member_count_text(count: i64) -> String {
    format!("{count}人が参加中")
}

/// 中央の双方向矢印のジオメトリ: (dy, 向き) の組。
/// 線は中心から左右 44、矢じりは向き側の端から 14 戻る。
pub const ARROW_ROWS: [(i32, i32); 2] = [(-16, 1), (16, -1)];
pub const ARROW_HALF_LEN: i32 = 44;
pub const ARROW_TIP_BACK: i32 = 14;
pub const ARROW_WIDTH: i32 = 7;

/// アイコン URL として使えるか（fetch_guild_icon_bytes の
/// `url.startswith("http")` 判定）。
pub fn icon_url_acceptable(url: &str) -> bool {
    url.starts_with("http")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_constants() {
        assert_eq!((CARD_W, CARD_H), (920, 400));
        assert_eq!(CENTERS, [(215, 215), (705, 215)]);
        assert_eq!(icon_origin(CENTERS[0]), (131, 131));
        assert_eq!(name_y(215), 313);
        assert_eq!(count_y(215), 355);
        assert_eq!(SIDE_COLORS[0], ACCENT);
        assert_eq!(SIDE_COLORS[1], ACCENT2);
    }

    #[test]
    fn fit_font_steps_down_by_two() {
        // 幅 = サイズ * 10 とする疑似メトリクス: 幅 360 以下になるのは 36。
        // start=44, min=16 のとき 44,42,...,38 は超過、36 で収まる。
        assert_eq!(fit_font_size(|s| s * 10, 44, 16, 360), 36);
        // 最初から収まれば start のまま。
        assert_eq!(fit_font_size(|s| s, 30, 16, 360), 30);
        // どこまで下げても収まらなければ min_size。
        assert_eq!(fit_font_size(|_| 10_000, 30, 16, 360), 16);
    }

    #[test]
    fn placeholder_and_texts() {
        assert_eq!(placeholder_initial("鯖A"), '鯖');
        assert_eq!(placeholder_initial(""), '?');
        assert_eq!(placeholder_font_size(168), 87); // int(168 * 0.52)
        assert_eq!(member_count_text(3), "3人が参加中");
        assert!(icon_url_acceptable("https://cdn.example/x.png"));
        assert!(!icon_url_acceptable(""));
        assert!(!icon_url_acceptable("ftp://x"));
    }
}
