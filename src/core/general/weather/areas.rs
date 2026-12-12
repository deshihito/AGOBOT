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

pub fn __data_BLOCKS() -> &'static Vec<(String, String, Vec<(String, String)>)> {
    static DATA: std::sync::OnceLock<Vec<(String, String, Vec<(String, String)>)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (
                "010100",
                "北海道",
                (
                    ("011000", "宗谷地方"),
                    ("012000", "上川・留萌地方"),
                    ("013000", "網走・北見・紋別地方"),
                    ("014030", "十勝地方"),
                    ("014100", "釧路・根室地方"),
                    ("015000", "胆振・日高地方"),
                    ("016000", "石狩・空知・後志地方"),
                    ("017000", "渡島・檜山地方"),
                ),
            ),
            (
                "010200",
                "東北",
                (
                    ("020000", "青森県"),
                    ("030000", "岩手県"),
                    ("040000", "宮城県"),
                    ("050000", "秋田県"),
                    ("060000", "山形県"),
                    ("070000", "福島県"),
                ),
            ),
            (
                "010300",
                "関東甲信",
                (
                    ("080000", "茨城県"),
                    ("090000", "栃木県"),
                    ("100000", "群馬県"),
                    ("110000", "埼玉県"),
                    ("120000", "千葉県"),
                    ("130000", "東京都"),
                    ("140000", "神奈川県"),
                    ("190000", "山梨県"),
                    ("200000", "長野県"),
                ),
            ),
            (
                "010400",
                "東海",
                (
                    ("210000", "岐阜県"),
                    ("220000", "静岡県"),
                    ("230000", "愛知県"),
                    ("240000", "三重県"),
                ),
            ),
            (
                "010500",
                "北陸",
                (
                    ("150000", "新潟県"),
                    ("160000", "富山県"),
                    ("170000", "石川県"),
                    ("180000", "福井県"),
                ),
            ),
            (
                "010600",
                "近畿",
                (
                    ("250000", "滋賀県"),
                    ("260000", "京都府"),
                    ("270000", "大阪府"),
                    ("280000", "兵庫県"),
                    ("290000", "奈良県"),
                    ("300000", "和歌山県"),
                ),
            ),
            (
                "010700",
                "中国",
                (
                    ("310000", "鳥取県"),
                    ("320000", "島根県"),
                    ("330000", "岡山県"),
                    ("340000", "広島県"),
                ),
            ),
            (
                "010800",
                "四国",
                (
                    ("360000", "徳島県"),
                    ("370000", "香川県"),
                    ("380000", "愛媛県"),
                    ("390000", "高知県"),
                ),
            ),
            (
                "010900",
                "九州北部",
                (
                    ("350000", "山口県"),
                    ("400000", "福岡県"),
                    ("410000", "佐賀県"),
                    ("420000", "長崎県"),
                    ("430000", "熊本県"),
                    ("440000", "大分県"),
                ),
            ),
            (
                "011000",
                "九州南部・奄美",
                (
                    ("450000", "宮崎県"),
                    ("460040", "奄美地方"),
                    ("460100", "鹿児島県（奄美地方除く）"),
                ),
            ),
            (
                "011100",
                "沖縄",
                (
                    ("471000", "沖縄本島地方"),
                    ("472000", "大東島地方"),
                    ("473000", "宮古島地方"),
                    ("474000", "八重山地方"),
                ),
            ),
        )
    })
}

pub fn offices_of_block(block_code: String) -> Vec<(String, String)> {
    for (block, _label, offices) in __data_BLOCKS() {
        if block == block_code {
            return offices;
        }
    }
    ()
}

pub fn office_name(code: Option<String>) -> Option<String> {
    if !((code).is_some()) {
        return None;
    }
    OFFICE_NAMES
        .get(&code.as_deref().unwrap_or("None").to_string())
        .cloned()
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
    if OFFICE_NAMES.contains_key(&text) {
        return Some(text);
    }
    for (code, name) in OFFICE_NAMES.iter() {
        if name == text {
            return Some(code);
        }
    }
    for (code, name) in OFFICE_NAMES.iter() {
        if name.starts_with(&text) || name.contains(&text) {
            return Some(code);
        }
    }
    None
}

pub fn main() {
    let mut OFFICE_NAMES: HashMap<String, String> =
        todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
    let mut OFFICE_BLOCK: HashMap<String, String> =
        todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
    let mut BLOCK_LABELS: HashMap<String, String> = __data_BLOCKS()
        .iter()
        .filter_map(|__comp_item| {
            let (block, label, _o) = __comp_item.clone();
            Some((block, label))
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut MAJOR_CITIES: Vec<(String, String)> = (
        ("016000", "札幌"),
        ("040000", "仙台"),
        ("150000", "新潟"),
        ("130000", "東京"),
        ("170000", "金沢"),
        ("230000", "名古屋"),
        ("270000", "大阪"),
        ("340000", "広島"),
        ("390000", "高知"),
        ("400000", "福岡"),
        ("460100", "鹿児島"),
        ("471000", "那覇"),
    );
}
