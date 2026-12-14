//! 共通のカスタム絵文字（アプリ絵文字）。
//!
//! AGO BOT の Discord Developer Portal に登録されたアプリ絵文字45件の単一の定義場所。
//! ユーザー向け UI では Unicode 絵文字よりこちらを優先して使う。
//! カタログ: ~/workspace/goals/ago-bot/files/app-emoji-catalog-2026-11-06.md

pub const SUCCESS: &str = "<:success:1490985168100659322>";

pub const FAILED: &str = "<:failed:1490986584676368535>";

pub const LOADING: &str = "<a:POYOPOYO:1490724627805110392>";

pub fn __data_POYOPOYO() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| LOADING)
}

pub const THINKING: &str = "<:thinking:1561695212814995596>";

pub const COIN: &str = "<:AGO_COIN:1510157386361475082>";

pub fn __data_AGO_COIN() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| COIN)
}

pub const TICKET: &str = "<:PREMIUM_AGO_TICKET:1559334882809872474>";

pub fn __data_PREMIUM_AGO_TICKET() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| TICKET)
}

pub const AGO_TICKET: &str = "<:AGO_TICKET:1562021130259275778>";

pub const BACK: &str = "<:Back:1561700549236097034>";

pub const LEFT: &str = "<:Left:1561698207757500537>";

pub const RIGHT: &str = "<:Right:1561698129655373845>";

pub const SKIP_LEFT: &str = "<:skip_left:1564624328224538756>";

pub const SKIP_RIGHT: &str = "<:skip_right:1564624324508262500>";

pub const RESTART: &str = "<:restart:1563559489121030184>";

pub const RESET: &str = "<:reset:1563559487351160972>";

pub const SHUFFLE: &str = "<:shuffle:1563559485170122802>";

pub const GAME: &str = "<:game:1564624331663745034>";

pub const BOOK: &str = "<:book:1564624329889681418>";

pub const GEAR: &str = "<:gear:1564624326509203557>";

pub const CLOCK: &str = "<:clock:1563559483257655306>";

pub const LOUPE: &str = "<:loupe:1563559480069853245>";

pub const CROCK: &str = "<:crock:1561710960387956757>";

pub fn strip_leading_clock(text: String) -> String {
    {
        let __chars = "⏰";
        {
            let __s = &text;
            __s.strip_prefix(&CROCK).unwrap_or(__s).to_string()
        }
        .trim_start_matches(|__c: char| __chars.contains(__c))
        .to_string()
    }
    .trim()
    .to_string()
}

pub const MUSIC: &str = "<:music:1561710964238450809>";

pub const VOL: &str = "<:vol:1563559476265488414>";

pub const PAUSE: &str = "<:Pause:1561700510447312916>";

pub const DICE: &str = "<:dice:1561710962208280690>";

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

pub const Y_: &str = "<:y_:1563559481768411257>";

pub const THU: &str = "<:thu:1563559478220038175>";

pub const B_: &str = "<:b_:1563559473422016512>";

pub const G_: &str = "<:g_:1563559471048032376>";

fn main() {}
