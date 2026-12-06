//! Welcome and goodbye messages (ProBot-style join/leave notices).

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:4:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:5:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:6:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:8:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:13:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:14:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:15:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:16:0)

const KEY: &str = "welcome";

const MAX_MESSAGE: i64 = 1500;

const DEFAULT_WELCOME: &str = "**{user}** さん、{server} へようこそ！";

const DEFAULT_GOODBYE: &str = "**{name}** さんが退出しました。";

const PLACEHOLDERS: &str = "{user} / {name} / {server} / {count} / {id}";

fn __data_CARD_THEMES() -> &'static HashMap<String, HashMap<String, Any>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, Any>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "white",
                HashMap::from([
                    ("label", "ホワイト"),
                    ("bg", (255, 255, 255)),
                    ("ink", (44, 52, 74)),
                    ("mute", (150, 156, 170)),
                    ("accent", (59, 91, 255)),
                    ("ring", (127, 178, 201)),
                    ("line", (228, 232, 240)),
                ]),
            ),
            (
                "blue",
                HashMap::from([
                    ("label", "ブルー"),
                    ("bg", (233, 240, 255)),
                    ("ink", (35, 48, 84)),
                    ("mute", (120, 134, 168)),
                    ("accent", (37, 99, 235)),
                    ("ring", (96, 165, 250)),
                    ("line", (203, 219, 250)),
                ]),
            ),
            (
                "pink",
                HashMap::from([
                    ("label", "ピンク"),
                    ("bg", (255, 241, 246)),
                    ("ink", (84, 40, 62)),
                    ("mute", (178, 130, 152)),
                    ("accent", (236, 72, 153)),
                    ("ring", (249, 168, 212)),
                    ("line", (251, 207, 232)),
                ]),
            ),
            (
                "green",
                HashMap::from([
                    ("label", "グリーン"),
                    ("bg", (238, 250, 242)),
                    ("ink", (36, 64, 48)),
                    ("mute", (128, 160, 140)),
                    ("accent", (22, 163, 74)),
                    ("ring", (134, 239, 172)),
                    ("line", (204, 238, 216)),
                ]),
            ),
            (
                "dark",
                HashMap::from([
                    ("label", "ダーク"),
                    ("bg", (32, 36, 48)),
                    ("ink", (238, 241, 248)),
                    ("mute", (150, 158, 176)),
                    ("accent", (129, 160, 255)),
                    ("ring", (96, 118, 178)),
                    ("line", (62, 70, 90)),
                ]),
            ),
        ])
    })
}

const DEFAULT_CARD_THEME: &str = "white";

const _CARD_SS: i64 = 2;

fn _repo_root() -> Path {
    "リポジトリルートを返す (解決の正は core/paths.py)。";
    _shared_repo_root()
}

const _JP_PROBE: &str = "あア漢字かなカナ、。ーへようこそメンバー人！・";

fn _font_covers_japanese(path: String) -> bool {
    "フォントが日本語の基本字形を持つか (MIQ の _font_covers_japanese と同じ判定)。\n\n    Pillow で読み込めるだけでは日本語が □ になるため、cmap で実在を確認する。\n    fontTools が無い環境では判定できないため True を返し、従来動作を保つ。\n    ";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:79:4)
    // UNIMPLEMENTED: import fontTools.ttLib (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:80:8)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:83:4)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:84:8)
    let mut cmap = TTFont(path).getBestCmap();
    return _JP_PROBE.iter().all(|ch| cmap.contains(&ord(*ch)));
}

fn _pick_card_font_path() -> Option<String> {
    "カード用フォントのパスを1回だけ探索して返す。\n\n    日本語を描ける候補を優先し、無ければ (欧文だけでも描けるよう)\n    読み込める最初の候補にフォールバックする。\n    ";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:104:4)
    if _CARD_FONT_PATH != false {
        return Some(_CARD_FONT_PATH);
    }
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:107:4)
    let mut chosen: Option<String> = None;
    let mut fallback: Option<String> = None;
    for path in _FONT_CANDIDATES {
        if !path || !std::path::PathBuf::from(path).is_file() {
            continue;
        }
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:114:8)
        ImageFont.truetype(path, 20);
        if fallback == () {
            fallback = Some(path);
        }
        if _font_covers_japanese(path) {
            chosen = Some(path);
            break;
        }
    }
    if chosen == () {
        chosen = fallback;
        if chosen != () {
            logger.warning(
                "ウェルカムカード: 日本語を描けるフォントが見つかりませんでした (%s を使用)",
                chosen,
            );
        }
    }
    let mut _CARD_FONT_PATH = chosen;
    chosen
}

// UNIMPLEMENTED: function _card_font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:134:0)

fn _card_safe_name(name: String) -> String {
    let mut out = vec![];
    for ch in (name || "".to_string()) {
        let mut o = ord(ch);
        if o >= 126976 || 8592 <= o && o <= 11263 || (8205, 65039, 65038).contains(&o) || o < 32 {
            continue;
        }
        out.push(ch);
    }
    out.join("").trim().to_string() || "メンバー"
}

fn render_welcome_card(
    avatar_bytes: Option<Vec<u8>>,
    name: String,
    guild_name: String,
    member_count: Option<i64>,
    theme: String,
) -> Vec<u8> {
    "参加メッセージ用画像カード(PNG)を生成して bytes で返す。CPU処理なので to_thread で呼ぶこと。\n\n    レベルアップカード (cogs/general.py の render_levelup_card) と同じ白基調・\n    アバター+リングのレイアウトを踏襲する。\n    ";
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:171:4)
    let mut palette = __data_CARD_THEMES().get(&theme).cloned()
        || __data_CARD_THEMES()[(DEFAULT_CARD_THEME) as usize];
    let mut S = _CARD_SS;
    (W, H) = (CARD_W * S, CARD_H * S);
    fn px(v: f64) -> i64 {
        (round(v * (S as f64)) as i64)
    }
    let mut bg = (palette["bg"], 255);
    let mut ink = (palette["ink"], 255);
    let mut mute = (palette["mute"], 255);
    let mut accent = (palette["accent"], 255);
    let mut ring = (palette["ring"], 255);
    let mut line = (palette["line"], 255);
    let mut img = Image.new("RGBA", (W, H), (0, 0, 0, 0));
    let mut d = ImageDraw.Draw(img);
    d.rounded_rectangle(vec![0, 0, W - 1, H - 1]);
    let mut D = px(196);
    (ax, ay) = (px(56), H - D / 2);
    let mut ring_w = px(4);
    let mut R = D / 2 + px(8) + ring_w;
    (acx, acy) = (ax + D / 2, ay + D / 2);
    d.ellipse(vec![acx - R, acy - R, acx + R, acy + R]);
    let mut avatar = ();
    if avatar_bytes {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:200:8)
        avatar = Image
            .open(io::BytesIO(avatar_bytes))
            .convert("RGBA")
            .resize((D.clone(), D), Image.LANCZOS);
    }
    if avatar == () {
        avatar = Image.new("RGBA", (D.clone(), D), (235, 238, 245, 255));
        let mut ad = ImageDraw.Draw(avatar);
        ad.ellipse(vec![D * 0.34, D * 0.2, D * 0.66, D * 0.52]);
        ad.ellipse(vec![D * 0.18, D * 0.58, D * 0.82, D * 1.15]);
    }
    let mut amask = Image.new("L", (D.clone(), D), 0);
    ImageDraw.Draw(amask).ellipse(vec![0, 0, D - 1, D - 1]);
    img.paste(avatar, (ax, ay), amask);
    let mut TX = ax + D + px(52);
    let mut right = W - px(56);
    let mut shown = _card_safe_name(name);
    let mut guild_shown = _card_safe_name(guild_name);
    let mut head_font = _card_font(px(54));
    let mut head = "WELCOME";
    while head_font.size > px(28) && d.textlength(head) > right - TX * 0.62 {
        head_font = _card_font(head_font.size - px(2));
    }
    d.text((TX, px(72)), head);
    let mut name_font = _card_font(px(64));
    while name_font.size > px(30) && d.textlength(shown) > right - TX {
        name_font = _card_font(name_font.size - px(2));
    }
    d.text((TX, px(148)), shown);
    let mut sub = format!("{} へようこそ！", guild_shown);
    if isinstance(member_count, int) && member_count >= 0 {
        sub += format!(" • メンバー {}人", member_count);
    }
    let mut sub_font = _card_font(px(30));
    while sub_font.size > px(20) && d.textlength(sub) > right - TX {
        sub_font = _card_font(sub_font.size - px(2));
    }
    d.text((TX, px(248)), sub);
    let mut out = img.resize((CARD_W, CARD_H), Image.LANCZOS);
    let mut buf = io::BytesIO();
    out.save(buf);
    buf.getvalue()
}

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    let mut theme = raw.get("welcome_image_theme");
    HashMap::from([
        ("welcome_enabled", bool(raw.get("welcome_enabled", false))),
        ("goodbye_enabled", bool(raw.get("goodbye_enabled", false))),
        (
            "welcome_channel_id",
            if isinstance(raw.get("welcome_channel_id"), int) {
                raw.get("welcome_channel_id")
            } else {
                ()
            },
        ),
        (
            "goodbye_channel_id",
            if isinstance(raw.get("goodbye_channel_id"), int) {
                raw.get("goodbye_channel_id")
            } else {
                ()
            },
        ),
        (
            "welcome_message",
            (raw.get("welcome_message") || DEFAULT_WELCOME.to_string())[unimplemented!()],
        ),
        (
            "goodbye_message",
            (raw.get("goodbye_message") || DEFAULT_GOODBYE.to_string())[unimplemented!()],
        ),
        (
            "welcome_image_enabled",
            bool(raw.get("welcome_image_enabled", false)),
        ),
        (
            "welcome_image_theme",
            if __data_CARD_THEMES().contains_key(&theme) {
                theme
            } else {
                DEFAULT_CARD_THEME
            },
        ),
    ])
}

fn _member_name(member: Any) -> String {
    getattr(member, "display_name", ()) || getattr(member, "name", "メンバー")
}

fn _avatar_url(member: Any) -> Option<String> {
    let mut avatar = getattr(member, "display_avatar", ());
    Some(getattr(avatar, "url", ()))
}

// UNIMPLEMENTED: function build_embed: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:269:0)

// UNIMPLEMENTED: class WelcomeMessageButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:290:0)

// UNIMPLEMENTED: class WelcomeTestButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:308:0)

// UNIMPLEMENTED: class WelcomeImageThemeButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:334:0)

// UNIMPLEMENTED: class WelcomeMessageModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:352:0)

// UNIMPLEMENTED: class WelcomeSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:382:0)

fn build_view(cog: Any, guild_id: i64) -> WelcomeSettingsView {
    WelcomeSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    (CARD_W, CARD_H) = (1000, 360);
    let mut _REPO_ROOT = _repo_root();
    let mut _FONT_CANDIDATES = (
        (_REPO_ROOT / "assets" / "fonts" / "MPLUSRounded1c-Regular.ttf".to_string()),
        (_REPO_ROOT / "assets" / "fonts" / "HachiMaruPop-Regular.ttf".to_string()),
        (_REPO_ROOT / "font.ttf".to_string()),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    );
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:95:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:428:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:452:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:503:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/welcome.py:512:0)
}
