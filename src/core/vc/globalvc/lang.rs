//! グローバルVCの言語まわり（ルームの言語と、サーバーごとの表示フィルタ）。
//!
//! ルームは作成したサーバーの言語設定（/support の言語設定）を持ち、ルーム一覧は
//! 原則として「見る側のサーバーと同じ言語のルーム」だけを出す。言語が未設定の
//! ルーム（この仕組みより前に作られたルーム）は全言語に表示する。
//!
//! サーバーごとの上書きは guild_settings の "gvc" セクションに保存する:
//! - 未設定: サーバーの言語設定に従う（デフォルト）
//! - "all": すべての言語のルームを表示
//! - 言語コード: その言語のルームだけを表示

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:13:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:15:0)

const GVC_SETTINGS_SECTION: &str = "gvc";

const LANG_OVERRIDE_KEY: &str = "lang_filter";

const LOCALE_LABELS: &[(&str, &str)] = &[("ja", "日本語"), ("en", "English"), ("zh", "中文"), ("ko", "한국어"), ("id", "Bahasa Indonesia"), ("th", "ไทย"), ("ar", "العربية"), ("hi", "हिन्दी")];

fn locale_label(code: String) -> String {
    LOCALE_LABELS.iter().find(|(k, _)| *k == code).map(|(_, v)| *v).unwrap_or(code).to_string()
}

// UNIMPLEMENTED: function _store: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:32:0)

fn server_locale(guild_id: i64) -> String {
    "サーバーの言語設定（localization の guild_locale）。失敗時は既定の ja。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:40:4)
    // UNIMPLEMENTED: import core.support.localization (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:41:8)
    return localization.guild_locale(guild_id);
}

fn lang_override(guild_id: i64) -> Option<String> {
    "GVC表示言語の上書き。None = サーバー設定に従う、\"all\" = すべて、それ以外は言語コード。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/lang.py:51:4)
    let mut raw = _store().get(guild_id, GVC_SETTINGS_SECTION).get(LANG_OVERRIDE_KEY);
    Some(if isinstance(raw, str) && raw { raw } else { () })
}

fn effective_filter_lang(guild_id: Option<i64>) -> Option<String> {
    "一覧に出す言語。None なら全言語を出す（フィルタなし）。";
    if guild_id == () {
        return None;
    }
    let mut override = lang_override(guild_id);
    if override == "all" {
        return None;
    }
    if override {
        return override;
    }
    Some(server_locale(guild_id))
}

fn room_visible(room_language: String, filter_lang: Option<String>) -> bool {
    "そのルームを一覧に出すか。言語未設定のルームは常に出す。";
    if filter_lang == () {
        return true;
    }
    if room_language.is_empty() {
        return true;
    }
    room_language == filter_lang
}

fn main() {
    let mut logger = logging::getLogger("cogs.sio_globalVC");
}
