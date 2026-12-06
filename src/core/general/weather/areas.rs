//! 天気予報の対象地域表（気象庁 bosai の予報区コード）。
//!
//! 気象庁の予報JSONは「発表官署（office）」コード単位で配信される
//! （https://www.jma.go.jp/bosai/forecast/data/forecast/{code}.json）。
//! 全域分の対応表（area.json、約260KB）を丸ごと同梱すると Pi の容量と
//! 保守（区域改編への追随）の両面で重いため、ここには発表官署58件と
//! 地方ブロック11件だけを抜き出した小さな表を持つ（約4KB）。
//!
//! - 一次細分区域（class10）や地点（class20）は予報JSON側に名前・値が
//!   入っているため、カード表示は JSON の先頭区域を使う。表は
//!   「どの office コードを選ぶか」の解決専用。
//! - 区域の新設・改称があっても、コードが変わらなければ予報は引ける。
//!   名称の追随はこの表の差し替えだけで済む。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/weather/areas.py:16:0)

// UNIMPLEMENTED: function offices_of_block: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/weather/areas.py:65:0)

fn office_name(code: Option<String>) -> Option<String> {
    "office コードの表示名（表に無ければ None）。";
    if !code {
        return None;
    }
    Some(OFFICE_NAMES.get((code.to_string())))
}

fn resolve_area(query: Option<String>) -> Option<String> {
    "コード／名称から office コードを解決する（/quick 等の文字列指定用）。\n\n    - 6桁のコードがそのまま表にあればそれを返す。\n    - 表示名の完全一致・部分一致（前方優先）でも解決する。\n    - 解決できなければ None。\n    ";
    if !query {
        return None;
    }
    let mut text = (query.to_string()).trim().to_string();
    if OFFICE_NAMES.contains(&text) {
        return Some(text);
    }
    for (code, name) in OFFICE_NAMES.items() {
        if name == text {
            return Some(code);
        }
    }
    for (code, name) in OFFICE_NAMES.items() {
        if name.startswith(text) || name.contains(&text) {
            return Some(code);
        }
    }
    None
}

fn main() {
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/weather/areas.py:20:0)
    let mut OFFICE_NAMES: HashMap<String, String> = unimplemented!();
    let mut OFFICE_BLOCK: HashMap<String, String> = unimplemented!();
    let mut BLOCK_LABELS: HashMap<String, String> = unimplemented!();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/weather/areas.py:49:0)
}
