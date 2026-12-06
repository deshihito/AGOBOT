//! レベルアップカードの描画と通知。元 cogs/general.py から分割。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:3:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:5:0)

// UNIMPLEMENTED: import exp (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:6:0)

const LEVELUP_SECTION: &str = "levelup_notify";

// UNIMPLEMENTED: function get_levelup_settings: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:11:0)

const _LEVELUP_SS: i64 = 2;

const _LEVELUP_LATIN_FONTS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
);

fn _levelup_pick_font() -> (Option<String>, bool) {
    "本文用フォント(CJK 可なら True)を返す(初回のみ探索)。";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:100:4)
    if _LEVELUP_FONT_PICK != () {
        return _LEVELUP_FONT_PICK;
    }
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:103:4)
    let mut pick: (Option<String>, bool) = (None, false);
    for (cjk, paths) in ((true, _LEVELUP_CJK_FONTS), (false, _LEVELUP_LATIN_FONTS)) {
        for path in paths {
            if !path || !os.path.exists(path) {
                continue;
            }
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:110:12)
            ImageFont.truetype(path, 20);
            pick = (Some(path), cjk);
            break;
        }
        if pick[0] {
            break;
        }
    }
    let mut _LEVELUP_FONT_PICK = pick;
    pick
}

fn _levelup_pick_display_font() -> Option<String> {
    "「LEVEL UP」などの見出しに使う極太ディスプレイフォントを返す。\n\n    参考画像に寄せるため、まず専用の太字サンセリフ体(Bahnschrift / Oswald / Anton 等)を探し、\n    無ければ本文フォントにフォールバックする。\n    ";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:129:4)
    if _LEVELUP_DISPLAY_PICK != false {
        return Some(_LEVELUP_DISPLAY_PICK);
    }
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:132:4)
    let mut chosen: Option<String> = None;
    for path in _LEVELUP_DISPLAY_FONTS {
        if !path || !os.path.exists(path) {
            continue;
        }
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:138:8)
        ImageFont.truetype(path, 20);
        chosen = Some(path);
        break;
    }
    if chosen == () {
        chosen = Some(_levelup_pick_font()[0]);
    }
    let mut _LEVELUP_DISPLAY_PICK = chosen;
    chosen
}

// UNIMPLEMENTED: function _levelup_font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:151:0)

// UNIMPLEMENTED: function _levelup_display_font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:166:0)

// UNIMPLEMENTED: function _levelup_draw_tracked: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:178:0)

fn _levelup_safe_name(name: String, can_cjk: bool) -> String {
    "画像に描けない文字(絵文字など)を落とす。日本語フォントが無ければASCIIのみ。";
    let mut out = vec![];
    for ch in (name || "".to_string()) {
        let mut o = ord(ch);
        if o >= 126976 || 8592 <= o && o <= 11263 || (8205, 65039, 65038).contains(&o) || o < 32 {
            continue;
        }
        if !can_cjk && o > 126 {
            continue;
        }
        out.push(ch);
    }
    out.join("").trim().to_string()
}

fn levelup_xp_info(chat_exp: i64, vc_exp: i64) -> (f64, i64, i64) {
    "次の general レベルまでの (進捗 0..1, チャットの残りEXP, VCの残りEXP)。\n\n    進捗の定義はサーバー活動ボード (exp_board) の general 軸と同じ\n    「chat/vc 両軸のレベル内進捗の平均」。\n    ";
    (_, ccur, cneed) = level_from_exp((chat_exp || 0 as i64), CHAT_EXP_BASE, CHAT_EXP_RATIO);
    (_, vcur, vneed) = level_from_exp((vc_exp || 0 as i64), VC_EXP_BASE, VC_EXP_RATIO);
    let mut frac = 0.0;
    if cneed > 0 {
        frac += ccur / cneed;
    }
    if vneed > 0 {
        frac += vcur / vneed;
    }
    (
        std::cmp::min(1.0, frac / 2.0),
        std::cmp::max(0, cneed - ccur),
        std::cmp::max(0, vneed - vcur),
    )
}

// UNIMPLEMENTED: function render_levelup_card: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:229:0)

struct LevelUpMixin {}

impl LevelUpMixin {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:494:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:496:4)

    // UNIMPLEMENTED: decorator @staticmethod (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:512:4)
    // UNIMPLEMENTED: function _levelup_can_post: parameter `me` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:512:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:521:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:533:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:573:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:631:4)
}

fn main() {
    (LEVELUP_CARD_W, LEVELUP_CARD_H) = (1000, 360);
    let mut _LEVELUP_CJK_FONTS = (
        os.getenv("LEVELUP_FONT_PATH") || "",
        (_REPO_ROOT / "assets" / "fonts" / "MPLUSRounded1c-Regular.ttf".to_string()),
        (_REPO_ROOT / "font.ttf".to_string()),
        "C:/Windows/Fonts/meiryob.ttc",
        "C:/Windows/Fonts/YuGothB.ttc",
        "C:/Windows/Fonts/msgothic.ttc",
        "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Bold.otf",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/ipaexfont-gothic/ipaexg.ttf",
        "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
        "/usr/share/fonts/truetype/takao-gothic/TakaoPGothic.ttf",
    );
    let mut _LEVELUP_DISPLAY_FONTS = (
        os.getenv("LEVELUP_DISPLAY_FONT_PATH") || "",
        (_REPO_ROOT / "assets" / "fonts" / "DelaGothicOne-Regular.ttf".to_string()),
        "/usr/share/fonts/truetype/bahnschrift/bahnschrift.ttf",
        "/usr/share/fonts/truetype/oswald/Oswald-Medium.ttf",
        "/usr/share/fonts/truetype/oswald/Oswald-SemiBold.ttf",
        "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-SemiBold.ttf",
        "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf",
        "C:/Windows/Fonts/bahnschrift.ttf",
        "C:/Windows/Fonts/BAHNSCHRIFT.TTF",
        "/usr/share/fonts/truetype/anton/Anton-Regular.ttf",
        "/usr/share/fonts/truetype/bebasneue/BebasNeue-Regular.ttf",
        "/usr/share/fonts/truetype/archivo-black/ArchivoBlack-Regular.ttf",
        "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf",
        "/usr/share/fonts/truetype/oswald/Oswald-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansDisplay-Black.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansDisplay-CondensedBlack.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/System/Library/Fonts/Supplemental/Impact.ttf",
        "/System/Library/Fonts/Supplemental/Arial Black.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "C:/Windows/Fonts/impact.ttf",
        "C:/Windows/Fonts/ariblk.ttf",
        "C:/Windows/Fonts/arialbd.ttf",
    );
    let mut _LEVELUP_FONT_PICK: Option<(Option<String>, bool)> = None;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup.py:95:0)
}
