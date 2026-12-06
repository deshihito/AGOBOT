//! 共通のカスタム絵文字（アプリ絵文字）。
//!
//! AGO BOT の Discord Developer Portal に登録されたアプリ絵文字45件の単一の定義場所。
//! ユーザー向け UI では Unicode 絵文字よりこちらを優先して使う。
//! カタログ: ~/workspace/goals/ago-bot/files/app-emoji-catalog-2026-11-06.md

const SUCCESS: &str = "<:success:1490985168100659322>";

const FAILED: &str = "<:failed:1490986584676368535>";

const LOADING: &str = "<a:POYOPOYO:1490724627805110392>";

const THINKING: &str = "<:thinking:1561695212814995596>";

const COIN: &str = "<:AGO_COIN:1510157386361475082>";

const TICKET: &str = "<:PREMIUM_AGO_TICKET:1559334882809872474>";

const AGO_TICKET: &str = "<:AGO_TICKET:1562021130259275778>";

const BACK: &str = "<:Back:1561700549236097034>";

const LEFT: &str = "<:Left:1561698207757500537>";

const RIGHT: &str = "<:Right:1561698129655373845>";

const SKIP_LEFT: &str = "<:skip_left:1564624328224538756>";

const SKIP_RIGHT: &str = "<:skip_right:1564624324508262500>";

const RESTART: &str = "<:restart:1563559489121030184>";

const RESET: &str = "<:reset:1563559487351160972>";

const SHUFFLE: &str = "<:shuffle:1563559485170122802>";

const GAME: &str = "<:game:1564624331663745034>";

const BOOK: &str = "<:book:1564624329889681418>";

const GEAR: &str = "<:gear:1564624326509203557>";

const CLOCK: &str = "<:clock:1563559483257655306>";

const LOUPE: &str = "<:loupe:1563559480069853245>";

const CROCK: &str = "<:crock:1561710960387956757>";

fn strip_leading_clock(text: String) -> String {
    "文頭の時計絵文字（⏰ そのもの／CROCK マークアップ）を外す。\n\n    lstrip(CROCK) はマークアップの文字集合で削ってしまうため使わない\n    （通常文の先頭文字まで巻き込む）。\n    ";
    text.removeprefix(CROCK).lstrip("⏰").strip()
}

const MUSIC: &str = "<:music:1561710964238450809>";

const VOL: &str = "<:vol:1563559476265488414>";

const PAUSE: &str = "<:Pause:1561700510447312916>";

const DICE: &str = "<:dice:1561710962208280690>";

const JINROU: &str = "<:JINROU:1490254581358264382>";

const URANAI: &str = "<:URANAI:1490255412837093568>";

const KYOJIN: &str = "<:KYOJIN:1490254596642439259>";

const REIBAI: &str = "<:REIBAI:1490254594809266297>";

const KISHI: &str = "<:KISHI:1490254592800456794>";

const MASAI: &str = "<:MASAI:1490254590757572758>";

const MENHERA: &str = "<:MENHERA:1490254584739008522>";

const PANYA: &str = "<:PANYA:1490254577558093944>";

const NYUROU: &str = "<:NYUROU:1490254582977134672>";

const NYUROU_LOWER: &str = "<:nyurou:1490254586575851621>";

const AGOMUNI: &str = "<:AGOMUNI:1490254579336613898>";

const AGOMUNIMUNI: &str = "<a:AGOMUNIMUNI:1490255555632037909>";

const HAGE: &str = "<:hage:1491033609929490492>";

const BAKUHATU: &str = "<a:BAKUHATU:1490259644717993995>";

const BAKUHATU_STATIC: &str = "<:bakuhatu:1491033612114591927>";

const IMG_2977: &str = "<:IMG_2977:1491033617667985490>";

const Y_: &str = "<:y_:1563559481768411257>";

const THU: &str = "<:thu:1563559478220038175>";

const B_: &str = "<:b_:1563559473422016512>";

const G_: &str = "<:g_:1563559471048032376>";

fn main() {
    let mut POYOPOYO = LOADING;
    let mut AGO_COIN = COIN;
    let mut PREMIUM_AGO_TICKET = TICKET;
}
