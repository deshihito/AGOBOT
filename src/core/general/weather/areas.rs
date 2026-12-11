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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: function offices_of_block: return type annotation has no Rust equivalent in v1 (core/general/weather/areas.py:65:0)

pub fn office_name(code: Option<String>) -> Option<String> {
    if !((code).is_some()) {
        return None;
    }
    Some(OFFICE_NAMES.get(code.as_deref().unwrap_or("None").to_string()))
}

pub fn resolve_area(query: Option<String>) -> Option<String> {
    if !((query).is_some()) {
        return None;
    }
    let mut text = query
        .as_deref()
        .unwrap_or("None")
        .to_string()
        .trim()
        .to_string();
    if OFFICE_NAMES.contains(&text) {
        return Some(text);
    }
    for (code, name) in OFFICE_NAMES.iter() {
        if name == text {
            return Some(code);
        }
    }
    for (code, name) in OFFICE_NAMES.iter() {
        if name.startswith(text) || name.contains(&text) {
            return Some(code);
        }
    }
    None
}

pub fn main() {
    // UNIMPLEMENTED: annotated assignment `BLOCKS` has an unsupported type annotation (core/general/weather/areas.py:20:0)
    let mut OFFICE_NAMES: HashMap<String, String> =
        todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
    let mut OFFICE_BLOCK: HashMap<String, String> =
        todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
    let mut BLOCK_LABELS: HashMap<String, String> = BLOCKS
        .into_iter()
        .filter_map(|__comp_item| {
            let (block, label, _o) = __comp_item.clone();
            Some((block, label))
        })
        .collect::<std::collections::HashMap<_, _>>();
    // UNIMPLEMENTED: annotated assignment `MAJOR_CITIES` has an unsupported type annotation (core/general/weather/areas.py:49:0)
}
