//! meme 作成（画像＋上下テキスト）。元 cogs/general.py から分割。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:3:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:5:0)

// UNIMPLEMENTED: import core.general.attachment_wait (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:6:0)

// UNIMPLEMENTED: import miq.miq (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:11:0)

const MEME_MAX_EDGE: i64 = 1200;

const MEME_MAX_TEXT: i64 = 100;

const MEME_WAIT_TIMEOUT: f64 = 120.0;

const MEME_IMAGE_EXTS: (&str, &str, &str, &str, &str, &str) =
    (".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp");

fn _meme_font_path() -> Option<String> {
    "meme 用に太めのフォントを優先して選ぶ (DelaGothicOne → M PLUS 系 → 既定)。";
    let mut fonts = _miq_available_fonts();
    let mut bold_file = _MIQ_ASSET_FONTS / "MPLUSRounded1c-Bold.ttf";
    if bold_file.exists() {
        return Some((bold_file.to_string()));
    }
    for needle in ("delagothic", "mplus", "rocknroll", "reggae") {
        for (_key, _label, path) in fonts {
            if path
                && std::path::PathBuf::from(path)
                    .name
                    .lower()
                    .replace("_", "")
                    .contains(&needle)
            {
                return Some(path);
            }
        }
    }
    Some(if fonts { fonts[0][2] } else { () })
}

// UNIMPLEMENTED: function _meme_fit: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:35:0)

// UNIMPLEMENTED: function render_meme_png: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:55:0)

// UNIMPLEMENTED: function _meme_image_attachment: parameter `message` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:111:0)

// UNIMPLEMENTED: class MemeTextModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:130:0)

// UNIMPLEMENTED: class MemeCancelView: inheritance from AttachmentWaitCancelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:161:0)

struct MemeMixin {}

impl MemeMixin {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:173:4)

    fn _meme_font_for(&self, user_id: i64) -> Option<String> {
        "ユーザーの MIQ フォント設定があればそれを、無ければ meme 用の太めフォントを返す。";
        let mut prefs = miq_get_prefs(user_id);
        if prefs.get("font") {
            let mut path = next(
                _miq_available_fonts()
                    .iter()
                    .filter(|(k, _label, p)| k == prefs["font"])
                    .map(|(k, _label, p)| p)
                    .collect(),
                (),
            );
            if path {
                return Some(path);
            }
        }
        _meme_font_path()
    }

    // UNIMPLEMENTED: decorator @staticmethod (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:188:4)
    fn _meme_size_limit(&self) -> i64 {
        let mut limit = getattr(guild, "filesize_limit", ()) || MEME_MAX_IMAGE_BYTES;
        std::cmp::min((limit as i64), MEME_MAX_IMAGE_BYTES)
    }

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:193:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:214:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:237:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:287:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/meme.py:306:4)
}

fn main() {
    let mut MEME_MAX_IMAGE_BYTES = 8 * 1024 * 1024;
}
