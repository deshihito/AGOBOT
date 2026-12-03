//! 共通のカスタム絵文字（アプリ絵文字）の定義。
//! 元: core/support/emojis.py
//!
//! AGO BOT の Discord Developer Portal に登録されたアプリ絵文字45件の
//! 単一の定義場所。値は原本から逐語転記した。

// --- 汎用ステータス ---
pub const SUCCESS: &str = "<:success:1490985168100659322>";
pub const FAILED: &str = "<:failed:1490986584676368535>";
pub const LOADING: &str = "<a:POYOPOYO:1490724627805110392>";
pub const POYOPOYO: &str = LOADING;
pub const THINKING: &str = "<:thinking:1561695212814995596>";

// --- 通貨・チケット ---
pub const COIN: &str = "<:AGO_COIN:1510157386361475082>";
pub const AGO_COIN: &str = COIN;
pub const TICKET: &str = "<:PREMIUM_AGO_TICKET:1559334882809872474>";
pub const PREMIUM_AGO_TICKET: &str = TICKET;
pub const AGO_TICKET: &str = "<:AGO_TICKET:1562021130259275778>";

// --- ナビゲーション・操作 ---
pub const BACK: &str = "<:Back:1561700549236097034>";
pub const LEFT: &str = "<:Left:1561698207757500537>";
pub const RIGHT: &str = "<:Right:1561698129655373845>";
pub const SKIP_LEFT: &str = "<:skip_left:1564624328224538756>";
pub const SKIP_RIGHT: &str = "<:skip_right:1564624324508262500>";
pub const RESTART: &str = "<:restart:1563559489121030184>";
pub const RESET: &str = "<:reset:1563559487351160972>";
pub const SHUFFLE: &str = "<:shuffle:1563559485170122802>";

// --- パネル・情報 ---
pub const GAME: &str = "<:game:1564624331663745034>";
pub const BOOK: &str = "<:book:1564624329889681418>";
pub const GEAR: &str = "<:gear:1564624326509203557>";
pub const CLOCK: &str = "<:clock:1563559483257655306>";
pub const LOUPE: &str = "<:loupe:1563559480069853245>";
pub const CROCK: &str = "<:crock:1561710960387956757>";

/// 文頭の時計絵文字（⏰ そのもの／CROCK マークアップ）を外す。
/// Python 版 strip_leading_clock: removeprefix(CROCK) → lstrip("⏰") → strip()。
/// lstrip(CROCK) はマークアップの文字集合で削ってしまうため使わない
/// （通常文の先頭文字まで巻き込む）。
pub fn strip_leading_clock(text: &str) -> String {
    let without_crock = text.strip_prefix(CROCK).unwrap_or(text);
    let without_clock = without_crock.trim_start_matches('⏰');
    without_clock.trim().to_string()
}

// --- 音楽・音声 ---
pub const MUSIC: &str = "<:music:1561710964238450809>";
pub const VOL: &str = "<:vol:1563559476265488414>";
pub const PAUSE: &str = "<:Pause:1561700510447312916>";
pub const DICE: &str = "<:dice:1561710962208280690>";

// --- 人狼・キャラクター系 ---
pub const JINROU: &str = "<:JINROU:1490254581358264382>";
pub const URANAI: &str = "<:URANAI:1490255412837093568>";
pub const KYOJIN: &str = "<:KYOJIN:1490254596642439259>";
pub const REIBAI: &str = "<:REIBAI:1490254594809266297>";
pub const KISHI: &str = "<:KISHI:1490254592800456794>";
pub const MASAI: &str = "<:MASAI:1490254590757572758>";
pub const MENHERA: &str = "<:MENHERA:1490254584739008522>";
pub const PANYA: &str = "<:PANYA:1490254577558093944>";
pub const NYUROU: &str = "<:NYUROU:1490254582977134672>";
pub const NYUROU_LOWER: &str = "<:nyurou:1490254586575851621>";
pub const AGOMUNI: &str = "<:AGOMUNI:1490254579336613898>";
pub const AGOMUNIMUNI: &str = "<a:AGOMUNIMUNI:1490255555632037909>";
pub const HAGE: &str = "<:hage:1491033609929490492>";
pub const BAKUHATU: &str = "<a:BAKUHATU:1490259644717993995>";
pub const BAKUHATU_STATIC: &str = "<:bakuhatu:1491033612114591927>";
pub const IMG_2977: &str = "<:IMG_2977:1491033617667985490>";

// --- その他（用途が限定的なもの） ---
pub const Y_: &str = "<:y_:1563559481768411257>";
pub const THU: &str = "<:thu:1563559478220038175>";
pub const B_: &str = "<:b_:1563559473422016512>";
pub const G_: &str = "<:g_:1563559471048032376>";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_python() {
        // オラクル（原本実行）で採取した代表値。
        assert_eq!(SUCCESS, "<:success:1490985168100659322>");
        assert_eq!(FAILED, "<:failed:1490986584676368535>");
        assert_eq!(LOADING, "<a:POYOPOYO:1490724627805110392>");
        assert_eq!(POYOPOYO, LOADING);
        assert_eq!(THINKING, "<:thinking:1561695212814995596>");
        assert_eq!(COIN, "<:AGO_COIN:1510157386361475082>");
        assert_eq!(AGO_COIN, COIN);
        assert_eq!(TICKET, "<:PREMIUM_AGO_TICKET:1559334882809872474>");
        assert_eq!(AGO_TICKET, "<:AGO_TICKET:1562021130259275778>");
        assert_eq!(BACK, "<:Back:1561700549236097034>");
        assert_eq!(CROCK, "<:crock:1561710960387956757>");
        assert_eq!(MUSIC, "<:music:1561710964238450809>");
        assert_eq!(JINROU, "<:JINROU:1490254581358264382>");
        assert_eq!(HAGE, "<:hage:1491033609929490492>");
        assert_eq!(Y_, "<:y_:1563559481768411257>");
    }

    #[test]
    fn strip_leading_clock_matches_python() {
        // オラクル（原本実行）で採取。
        let cases = [
            ("⏰ リマインダー", "リマインダー"),
            ("<:crock:1561710960387956757> 時刻です", "時刻です"),
            ("⏰⏰二重", "二重"),
            ("通常の文", "通常の文"),
            ("⏰", ""),
            ("  ⏰ 前に空白", "⏰ 前に空白"),
            ("<:crock:1561710960387956757>⏰両方", "両方"),
        ];
        for (input, expected) in cases {
            assert_eq!(strip_leading_clock(input), expected, "input={input}");
        }
    }
}
