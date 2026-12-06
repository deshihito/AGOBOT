//! MIQ（引用画像）の中核：フォント解決・絵文字フォールバック・基本描画・設定保存。元 cogs/general.py から分割。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:3:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:5:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:6:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:8:0)

// UNIMPLEMENTED: import exp.levelup (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:9:0)

const MIQ_MAX_CHARS: i64 = 400;

const MIQ_COOLDOWN: f64 = 3.0;

const MIQ_GIF_MAX_FRAMES: i64 = 24;

const MIQ_LINE_MAX_MESSAGES: i64 = 4;

const MIQ_LINE_MAX_IMAGES: i64 = 2;

const MIQ_RANDOM_POOL: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "quote",
    "manga",
    "music",
    "news",
    "xpost",
    "rpg",
    "blueprint",
    "pixel",
    "card",
    "neon",
    "dark",
    "pop",
    "pastel",
    "ticket",
    "note",
    "luxury",
    "tate",
    "novel",
    "glass",
);

// UNIMPLEMENTED: function miq_resolve_format: parameter `prefs_or_format` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:59:0)

fn _miq_repo_root() -> Path {
    "リポジトリルートを返す (解決の正は core/paths.py)。";
    _shared_repo_root()
}

fn _miq_af(name: String) -> String {
    (_MIQ_ASSET_FONTS / name.to_string())
}

const MIQ_THEMES: &[(&str, (&str, &str, (i64, i64, i64), (i64, i64, i64)))] = &[
    (
        "bw",
        ("Black/White (default)", "🖤", (0, 0, 0), (255, 255, 255)),
    ),
    ("wb", ("White/Black", "🤍", (255, 255, 255), (0, 0, 0))),
    ("navy", ("Navy/Ice", "💙", (9, 16, 38), (214, 232, 255))),
    ("rose", ("Wine/Rose", "❤️", (46, 8, 20), (255, 224, 232))),
    (
        "forest",
        ("Forest/Mint", "💚", (8, 30, 22), (212, 255, 232)),
    ),
    (
        "sepia",
        ("Paper/Brown", "🤎", (244, 235, 214), (62, 42, 22)),
    ),
];

const _MIQ_JP_PROBE: &str = "あア漢字かなカナ、。ー";

fn _font_covers_japanese(path: String) -> bool {
    "フォントが日本語の基本字形を持つか。読み込めるだけでは □ にならない。\n\n    fontTools が無い環境では判定できないため True を返し、従来動作を保つ。\n    matplotlib 経由などで fontTools が入っている環境では厳密に判定する。\n    ";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:161:4)
    // UNIMPLEMENTED: import fontTools.ttLib (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:162:8)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:165:4)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:166:8)
    let mut font = TTFont(path);
    let mut cmap = font.getBestCmap();
    return _MIQ_JP_PROBE.iter().all(|ch| cmap.contains(&ord(*ch)));
}

fn _miq_discover_asset_fonts() -> Vec<(String, String, String)> {
    "assets/fonts/ に置かれたフォントを自動で選択肢にする。\n\n    ユーザーが後からフォントファイル (.ttf/.otf/.ttc) を assets/fonts/ に\n    入れるだけで、コードを変更しなくても MIQ のフォント選択肢に出る。\n    ファイル名がそのまま表示名になり、キーはファイル名から作る。\n    日本語非対応のファイルは □ 防止のため除外する。\n    ";
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:186:4)
    if !_MIQ_ASSET_FONTS.is_dir() {
        return vec![];
    }
    let mut discovered: Vec<(String, String, String)> = vec![];
    for entry in {
        let mut __v = _MIQ_ASSET_FONTS.iterdir().clone();
        __v.sort();
        __v
    } {
        if !entry.is_file() || !(".ttf", ".otf", ".ttc").contains(&entry.suffix.lower()) {
            continue;
        }
        let mut path = (entry.to_string());
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:195:8)
        ImageFont.truetype(path, 20);
        if !_font_covers_japanese(path) {
            continue;
        }
        let mut key = re::sub("[^a-z0-9]+", "_", entry.stem.lower()).strip("_") || "asset";
        discovered.push((key, entry.stem, path));
    }
    discovered
}

fn _miq_available_fonts() -> Vec<(String, String, Option<String>)> {
    "利用可能なフォント [(key, label, path)] を返す(初回のみ探索)。常に1件以上返る。\n\n    以前は「Pillowで読み込めるか」だけで選んでいたため、日本語非対応の\n    フォントが選ばれて □ になることがあった。今は日本語対応も確認する。\n    assets/fonts/ に置かれたフォントは、上の _MIQ_FONT_DEFS に無くても\n    自動で選択肢に加わる。\n    ";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:215:4)
    if _MIQ_FONTS_CACHE != () {
        return _MIQ_FONTS_CACHE;
    }
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:218:4)
    let mut found: Vec<(String, String, Option<String>)> = vec![];
    for (key, label, paths) in _MIQ_FONT_DEFS {
        for path in paths {
            if !path || !os.path.exists(path) {
                continue;
            }
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:225:12)
            ImageFont.truetype(path, 20);
            if !_font_covers_japanese(path) {
                continue;
            }
            found.push((key, label, path));
            break;
        }
    }
    let mut _seen_paths = unimplemented!();
    let mut _seen_keys = unimplemented!();
    for (key, label, path) in _miq_discover_asset_fonts() {
        if _seen_paths.contains(&path) || _seen_keys.contains(&key) {
            continue;
        }
        found.push((key, label, path));
        _seen_paths.add(path);
        _seen_keys.add(key);
    }
    if found.is_empty() {
        let mut repo = _MIQ_REPO_FONT;
        if repo && os.path.exists(repo) {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:249:12)
            ImageFont.truetype(repo, 20);
            if _font_covers_japanese(repo) {
                found.push(("hachi", "Hachi Maru Pop (リポジトリ同梱)", repo));
            }
        }
    }
    if found.is_empty() {
        found.push(("default", "Default", _levelup_pick_font()[0]));
    }
    let mut _MIQ_FONTS_CACHE = found;
    found
}

// UNIMPLEMENTED: function _miq_load_font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:261:0)

const _MIQ_EMOJI_SIZE: i64 = 109;

const _MIQ_EMOJI_PATHS: (&str, &str, &str, &str) = (
    "assets/fonts/NotoColorEmoji.ttf",
    "assets/fonts/emoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji-Regular.ttf",
);

const _MIQ_SYMBOL_PATHS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
);

fn _miq_emoji_font_path() -> Option<String> {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:296:4)
    if _MIQ_EMOJI_PATH_CACHE != () {
        return Some(_MIQ_EMOJI_PATH_CACHE);
    }
    let mut _MIQ_EMOJI_PATH_CACHE = "";
    let mut root = _MIQ_REPO_ROOT;
    for cand in _MIQ_EMOJI_PATHS {
        let mut p = if !cand.startswith("/") {
            (root / cand.to_string())
        } else {
            cand
        };
        if os.path.exists(p) {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:304:12)
            // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:305:16)
            ImageFont.truetype(p, _MIQ_EMOJI_SIZE);
            _MIQ_EMOJI_PATH_CACHE = p;
            break;
        }
    }
    Some(_MIQ_EMOJI_PATH_CACHE || ())
}

// UNIMPLEMENTED: function _miq_font_cmap: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:316:0)

fn _miq_font_has_char(path: String, ch: String) -> bool {
    let mut cmap = _miq_font_cmap(path);
    if cmap == () {
        return true;
    }
    cmap.contains(&ord(ch))
}

fn _miq_split_units(text: String) -> Vec<String> {
    "絵文字シーケンス（VS16・肌色・ZWJ・キーキャップ）を1単位にまとめる。";
    let mut units: Vec<String> = vec![];
    let mut i = 0;
    let mut n = (text.len() as i64);
    while i < n {
        let mut unit = text[(i) as usize];
        i += 1;
        while i < n {
            let mut o = ord(text[(i) as usize]);
            if (65039, 65038).contains(&o) || 127995 <= o && o <= 127999 {
                unit += text[(i) as usize];
                i += 1;
                continue;
            }
            if o == 8205 && i + 1 < n {
                unit += text[(i) as usize] + text[(i + 1) as usize];
                i += 2;
                continue;
            }
            if o == 8419 {
                unit += text[(i) as usize];
                i += 1;
                break;
            }
            break;
        }
        units.push(unit);
    }
    units
}

fn _miq_unit_bases(unit: String) -> String {
    "単位から修飾子（VS・ZWJ・肌色・キーキャップ）を除いた実体文字だけ返す。";
    unit.iter()
        .filter(|ch| {
            !(65039, 65038, 8205, 8419).contains(&ord(**ch))
                && !127995 <= ord(**ch)
                && ord(**ch) <= 127999
        })
        .map(|ch| *ch)
        .collect()
        .join("")
}

fn _miq_is_emoji_unit(unit: String, emoji_path: Option<String>) -> bool {
    if !emoji_path {
        return false;
    }
    let mut bases = _miq_unit_bases(unit);
    if bases.is_empty() {
        return false;
    }
    let mut o = ord(bases[0]);
    if o < 8192 && !"©®".contains(bases[0]) {
        return false;
    }
    _miq_font_has_char(emoji_path, bases[0])
}

// UNIMPLEMENTED: function _miq_fallback_fonts: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:387:0)

// UNIMPLEMENTED: function _miq_unit_font: parameter `chain` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:419:0)

fn _miq_emoji_width(unit: String, size: i64, emoji_path: String) -> f64 {
    "カラー絵文字の実描画幅（縦横比を保って size 高さで貼ったときの幅）。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:432:4)
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:433:8)
    let mut font = ImageFont.truetype(emoji_path, _MIQ_EMOJI_SIZE);
    let mut tmp = Image.new("RGBA", (160, 160), (0, 0, 0, 0));
    ImageDraw.Draw(tmp).text((10, 10), unit);
    let mut bbox = tmp.getbbox();
    if !bbox {
        return (size as f64);
    }
    return (size * bbox[2] - bbox[0] / bbox[3] - bbox[1] as f64);
}

// UNIMPLEMENTED: function _miq_unit_width: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:447:0)

// UNIMPLEMENTED: function _miq_render_emoji_unit: parameter `layer` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:461:0)

// UNIMPLEMENTED: function _miq_draw_centered: parameter `layer` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:485:0)

// UNIMPLEMENTED: function _miq_wrap_units: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:523:0)

// UNIMPLEMENTED: function _miq_fit_units: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:551:0)

// UNIMPLEMENTED: function _miq_draw_units_line: parameter `layer` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:574:0)

// UNIMPLEMENTED: function _miq_units_width: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:595:0)

// UNIMPLEMENTED: function _miq_truncate_units: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:611:0)

// UNIMPLEMENTED: function _miq_draw_name_units: parameter `layer` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:641:0)

fn _miq_display_text(text: Option<String>) -> String {
    "名前・ユーザー名用：制御文字と改行だけ落とし、絵文字・記号は残す。";
    if !text {
        return "".to_string();
    }
    let mut out = vec![];
    for ch in text {
        let mut o = ord(ch);
        if o < 32 || o == 127 {
            out.push(" ".to_string());
        } else {
            out.push(ch);
        }
    }
    out.join("").trim().to_string()
}

fn _miq_clean_text(text: Option<String>) -> String {
    "引用テキストを整形する。\n\n    以前は絵文字・記号（U+1F000以上、U+2190〜U+2BFF、ZWJ、VSなど）を\n    ここで落としていたため、絵文字が消え、対応フォントが無い文字は\n    描画時に □ になっていた。今は落とさない。描画側が文字ごとに\n    フォールバックフォント／カラー絵文字を選び、どのフォントにも\n    無い文字だけを描画時に落とす（□ にはしない）。\n    ";
    text = Some(_MIQ_CUSTOM_EMOJI.sub("", text || ""));
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:709:4)
    text = Some(discord.utils.remove_markdown(text));
    let mut out: Vec<String> = vec![];
    for ch in text {
        let mut o = ord(ch);
        if ch == "\n" {
            out.push(ch);
        } else if ch == "\t" || o < 32 {
            out.push(" ".to_string());
        } else if (8203, 65279).contains(&o) {
            continue;
        } else {
            out.push(ch);
        }
    }
    let mut cleaned = re::sub("\\n{3,}", "\n\n", out.join("")).strip();
    if (cleaned.len() as i64) > MIQ_MAX_CHARS {
        cleaned = format!("{}{}", cleaned[unimplemented!()].rstrip(), "…");
    }
    cleaned
}

// UNIMPLEMENTED: function _miq_wrap: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:733:0)

// UNIMPLEMENTED: function _miq_fit: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:760:0)

// UNIMPLEMENTED: function _miq_mix: parameter `a` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:779:0)

// UNIMPLEMENTED: function _miq_lum: parameter `c` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:784:0)

// UNIMPLEMENTED: function _miq_contrast: parameter `color` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:788:0)

// UNIMPLEMENTED: function render_miq_frames: parameter `frames` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:800:0)

// UNIMPLEMENTED: function _miq_open_avatar: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:911:0)

// UNIMPLEMENTED: function render_miq_png: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:922:0)

// UNIMPLEMENTED: function _miq_save_png: parameter `img` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:931:0)

// UNIMPLEMENTED: function _miq_sticker_renderable: parameter `sticker` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:940:0)

// UNIMPLEMENTED: function _miq_is_image_attachment: parameter `att` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:947:0)

// UNIMPLEMENTED: function _miq_line_message_has_media: parameter `message` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:955:0)

// UNIMPLEMENTED: function _miq_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:994:0)

// UNIMPLEMENTED: function _miq_read_file: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1001:0)

fn _miq_write_file(payload: String) {
    MIQ_FILE.parent.mkdir();
    let mut tmp = MIQ_FILE.with_name(format!("{}{}", MIQ_FILE.name, ".tmp"));
    let mut f = tmp.open("w");
    f.write(payload);
    f.flush();
    os.fsync(f.fileno());
    os.replace(tmp, MIQ_FILE);
}

// UNIMPLEMENTED: function _miq_root: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1037:0)

// UNIMPLEMENTED: function miq_get_prefs: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1047:0)

fn miq_is_refusing(user_id: Option<i64>) -> bool {
    "そのユーザーが「自分のメッセージの引用を拒否」しているか。";
    if user_id == () {
        return false;
    }
    bool(miq_get_prefs(user_id)["refuse"])
}

// UNIMPLEMENTED: function miq_render_options: parameter `prefs` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1095:0)

// UNIMPLEMENTED: function is_miq_trigger: parameter `message` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1112:0)

struct MiqMixin {}

impl MiqMixin {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1132:4)

    fn _miq_cooldown_ok(&mut self, user_id: i64) -> bool {
        let mut now = time.monotonic();
        if now - self._miq_last.get(user_id, 0.0) < MIQ_COOLDOWN {
            return false;
        }
        self._miq_last[(user_id) as usize] = now;
        if (self._miq_last.len() as i64) > 500 {
            self._miq_last = unimplemented!();
        }
        true
    }

    fn _miq_pillow_missing(&mut self) {
        if !self._levelup_pillow_warned {
            self._levelup_pillow_warned = true;
            logger.warning("MIQ: Pillow が未インストールです (pip install pillow)");
        }
    }

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1150:4)

    // UNIMPLEMENTED: function _miq_output_view: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1158:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1173:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1217:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1246:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1297:4)
}

fn main() {
    (MIQ_W, MIQ_H) = (1200, 630);
    (MIQ_NEW_W, MIQ_NEW_H) = (1200, 675);
    let mut MIQ_FORMATS = HashMap::from([
        ("random", ("ランダム", DICE)),
        ("quote", ("引用 (従来)", "🖼️")),
        ("manga", ("漫画風", "💥")),
        ("music", ("音楽再生風", MUSIC)),
        ("line", ("LINE風", "💬")),
        ("news", ("ニュース速報風", "📺")),
        ("xpost", ("X投稿風", "🐦")),
        ("rpg", ("RPG風", GAME)),
        ("blueprint", ("設計図風", "📐")),
        ("pixel", ("レトロゲーム風", "👾")),
        ("card", ("トレカ風", "🎴")),
        ("neon", ("ネオン風", "🌃")),
        ("dark", ("ダーク風", "🎬")),
        ("pop", ("ポップ風", "💛")),
        ("pastel", ("パステル風", "🌸")),
        ("ticket", ("チケット風", AGO_TICKET)),
        ("note", ("ノート風", "📓")),
        ("pair", ("ペアハート風", "💞")),
        ("versus", ("VS対決風", "⚔️")),
        ("luxury", ("ゴールド縦書き風", "👑")),
        ("tate", ("和風縦書き風", "🎋")),
        ("novel", ("小説風", BOOK)),
        ("glass", ("グラスカード風", "💠")),
    ]);
    let mut _MIQ_REPO_ROOT = _miq_repo_root();
    let mut _MIQ_ASSET_FONTS = _MIQ_REPO_ROOT / "assets" / "fonts";
    let mut _MIQ_REPO_FONT = (_MIQ_REPO_ROOT / "font.ttf".to_string());
    let mut _MIQ_FONT_DEFS = (
        (
            "mplus",
            "M PLUS Rounded 1c",
            (
                os.getenv("MIQ_FONT_MPLUS") || "",
                _miq_af("MPLUSRounded1c-Medium.ttf".to_string()),
                _miq_af("MPLUSRounded1c-Regular.ttf".to_string()),
                _miq_af("MPLUSRounded1c-Bold.ttf".to_string()),
                _miq_af("mplus.ttf".to_string()),
                "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Medium.ttf",
                "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Regular.ttf",
                "/usr/share/fonts/truetype/google-fonts/MPLUSRounded1c-Medium.ttf",
                "C:/Windows/Fonts/MPLUSRounded1c-Medium.ttf",
                os.path
                    .expandvars("%LOCALAPPDATA%/Microsoft/Windows/Fonts/MPLUSRounded1c-Medium.ttf"),
                os.path
                    .expanduser("~/.local/share/fonts/MPLUSRounded1c-Medium.ttf"),
            ),
        ),
        (
            "notosans",
            "Noto Sans JP",
            (
                os.getenv("MIQ_FONT_NOTOSANS") || "",
                _miq_af("NotoSansJP-Regular.ttf".to_string()),
                _miq_af("NotoSansJP-Medium.ttf".to_string()),
                _miq_af("NotoSansJP[wght].ttf".to_string()),
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Regular.otf",
            ),
        ),
        (
            "notoserif",
            "Noto Serif JP",
            (
                os.getenv("MIQ_FONT_NOTOSERIF") || "",
                _miq_af("NotoSerifJP-Regular.ttf".to_string()),
                _miq_af("NotoSerifJP-Medium.ttf".to_string()),
                _miq_af("NotoSerifJP[wght].ttf".to_string()),
                "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
                "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc",
                "/usr/share/fonts/truetype/noto/NotoSerifCJK-Regular.ttc",
                "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc",
                "/usr/share/fonts/opentype/noto/NotoSerifCJKjp-Regular.otf",
            ),
        ),
        (
            "yugothic",
            "游ゴシック",
            (
                "C:/Windows/Fonts/YuGothM.ttc",
                "C:/Windows/Fonts/YuGothR.ttc",
                "/System/Library/Fonts/Supplemental/YuGothic.ttc",
            ),
        ),
        ("meiryo", "メイリオ", ("C:/Windows/Fonts/meiryo.ttc",)),
        (
            "hiragino",
            "ヒラギノ角ゴ",
            (
                "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
                "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
            ),
        ),
        (
            "hachi",
            "Hachi Maru Pop (リポジトリ同梱)",
            (os.getenv("MIQ_FONT_HACHI") || "", _MIQ_REPO_FONT),
        ),
    );
    let mut _MIQ_FONTS_CACHE: Option<Vec<(String, String, Option<String>)>> = None;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:290:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:291:0)
    let mut _MIQ_EMOJI_PATH_CACHE = ();
    let mut _MIQ_CUSTOM_EMOJI = re::compile("<a?:\\w+:\\d+>");
    let mut _MIQ_NO_LINE_START =
        set("。、，．,.!?！？」』）)］]｝}ー々ゝゞぁぃぅぇぉっゃゅょァィゥェォッャュョ…・:;：；");
    let mut _MIQ_CUSTOM_EMOJI_TOKEN = re::compile("<(a?):(\\w+):(\\d+)>");
    let mut MIQ_FILE = std::path::PathBuf::from(
        os.getenv("MIQ_DATA_PATH") || _MIQ_REPO_ROOT / "data" / "miq.json",
    );
    let mut _MIQ_STRAY_FILE = std::env::current_exe().unwrap().parents[2] / "data" / "miq.json";
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:977:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:990:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:991:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/miq/miq.py:1076:0)
}
