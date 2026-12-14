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
                "010100".to_string(),
                "北海道".to_string(),
                (
                    ("011000".to_string(), "宗谷地方".to_string()),
                    ("012000".to_string(), "上川・留萌地方".to_string()),
                    ("013000".to_string(), "網走・北見・紋別地方".to_string()),
                    ("014030".to_string(), "十勝地方".to_string()),
                    ("014100".to_string(), "釧路・根室地方".to_string()),
                    ("015000".to_string(), "胆振・日高地方".to_string()),
                    ("016000".to_string(), "石狩・空知・後志地方".to_string()),
                    ("017000".to_string(), "渡島・檜山地方".to_string()),
                ),
            ),
            (
                "010200".to_string(),
                "東北".to_string(),
                (
                    ("020000".to_string(), "青森県".to_string()),
                    ("030000".to_string(), "岩手県".to_string()),
                    ("040000".to_string(), "宮城県".to_string()),
                    ("050000".to_string(), "秋田県".to_string()),
                    ("060000".to_string(), "山形県".to_string()),
                    ("070000".to_string(), "福島県".to_string()),
                ),
            ),
            (
                "010300".to_string(),
                "関東甲信".to_string(),
                (
                    ("080000".to_string(), "茨城県".to_string()),
                    ("090000".to_string(), "栃木県".to_string()),
                    ("100000".to_string(), "群馬県".to_string()),
                    ("110000".to_string(), "埼玉県".to_string()),
                    ("120000".to_string(), "千葉県".to_string()),
                    ("130000".to_string(), "東京都".to_string()),
                    ("140000".to_string(), "神奈川県".to_string()),
                    ("190000".to_string(), "山梨県".to_string()),
                    ("200000".to_string(), "長野県".to_string()),
                ),
            ),
            (
                "010400".to_string(),
                "東海".to_string(),
                (
                    ("210000".to_string(), "岐阜県".to_string()),
                    ("220000".to_string(), "静岡県".to_string()),
                    ("230000".to_string(), "愛知県".to_string()),
                    ("240000".to_string(), "三重県".to_string()),
                ),
            ),
            (
                "010500".to_string(),
                "北陸".to_string(),
                (
                    ("150000".to_string(), "新潟県".to_string()),
                    ("160000".to_string(), "富山県".to_string()),
                    ("170000".to_string(), "石川県".to_string()),
                    ("180000".to_string(), "福井県".to_string()),
                ),
            ),
            (
                "010600".to_string(),
                "近畿".to_string(),
                (
                    ("250000".to_string(), "滋賀県".to_string()),
                    ("260000".to_string(), "京都府".to_string()),
                    ("270000".to_string(), "大阪府".to_string()),
                    ("280000".to_string(), "兵庫県".to_string()),
                    ("290000".to_string(), "奈良県".to_string()),
                    ("300000".to_string(), "和歌山県".to_string()),
                ),
            ),
            (
                "010700".to_string(),
                "中国".to_string(),
                (
                    ("310000".to_string(), "鳥取県".to_string()),
                    ("320000".to_string(), "島根県".to_string()),
                    ("330000".to_string(), "岡山県".to_string()),
                    ("340000".to_string(), "広島県".to_string()),
                ),
            ),
            (
                "010800".to_string(),
                "四国".to_string(),
                (
                    ("360000".to_string(), "徳島県".to_string()),
                    ("370000".to_string(), "香川県".to_string()),
                    ("380000".to_string(), "愛媛県".to_string()),
                    ("390000".to_string(), "高知県".to_string()),
                ),
            ),
            (
                "010900".to_string(),
                "九州北部".to_string(),
                (
                    ("350000".to_string(), "山口県".to_string()),
                    ("400000".to_string(), "福岡県".to_string()),
                    ("410000".to_string(), "佐賀県".to_string()),
                    ("420000".to_string(), "長崎県".to_string()),
                    ("430000".to_string(), "熊本県".to_string()),
                    ("440000".to_string(), "大分県".to_string()),
                ),
            ),
            (
                "011000".to_string(),
                "九州南部・奄美".to_string(),
                (
                    ("450000".to_string(), "宮崎県".to_string()),
                    ("460040".to_string(), "奄美地方".to_string()),
                    ("460100".to_string(), "鹿児島県（奄美地方除く）".to_string()),
                ),
            ),
            (
                "011100".to_string(),
                "沖縄".to_string(),
                (
                    ("471000".to_string(), "沖縄本島地方".to_string()),
                    ("472000".to_string(), "大東島地方".to_string()),
                    ("473000".to_string(), "宮古島地方".to_string()),
                    ("474000".to_string(), "八重山地方".to_string()),
                ),
            ),
        )
    })
}

pub fn __data_OFFICE_NAMES() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let mut __out: std::collections::HashMap<_, _> = std::collections::HashMap::new();
        for __comp_item in __data_BLOCKS().iter() {
            let (_block, _label, offices) = __comp_item.clone();
            for __comp_item in offices.iter() {
                let (code, name) = __comp_item.clone();
                __out.insert(code, name);
            }
        }
        __out
    })
}

pub fn __data_OFFICE_BLOCK() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let mut __out: std::collections::HashMap<_, _> = std::collections::HashMap::new();
        for __comp_item in __data_BLOCKS().iter() {
            let (block, _label, offices) = __comp_item.clone();
            for __comp_item in offices.iter() {
                let (code, _name) = __comp_item.clone();
                __out.insert(code, block);
            }
        }
        __out
    })
}

pub fn __data_BLOCK_LABELS() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __data_BLOCKS()
            .iter()
            .filter_map(|__comp_item| {
                let (block, label, _o) = __comp_item.clone();
                Some((block, label))
            })
            .collect::<std::collections::HashMap<_, _>>()
    })
}

pub fn __data_MAJOR_CITIES() -> &'static Vec<(String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("016000".to_string(), "札幌".to_string()),
            ("040000".to_string(), "仙台".to_string()),
            ("150000".to_string(), "新潟".to_string()),
            ("130000".to_string(), "東京".to_string()),
            ("170000".to_string(), "金沢".to_string()),
            ("230000".to_string(), "名古屋".to_string()),
            ("270000".to_string(), "大阪".to_string()),
            ("340000".to_string(), "広島".to_string()),
            ("390000".to_string(), "高知".to_string()),
            ("400000".to_string(), "福岡".to_string()),
            ("460100".to_string(), "鹿児島".to_string()),
            ("471000".to_string(), "那覇".to_string()),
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
    if !((code).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return { None };
    }
    __data_OFFICE_NAMES()
        .get(&format!("{}", code.clone().unwrap()))
        .cloned()
}

pub fn resolve_area(query: Option<String>) -> Option<String> {
    if !((query).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return { None };
    }
    let mut text = format!("{}", query.clone().unwrap()).trim().to_string();
    if __data_OFFICE_NAMES().contains_key(&text) {
        return Some(text);
    }
    for (code, name) in __data_OFFICE_NAMES().iter() {
        if name == text {
            return Some(code);
        }
    }
    for (code, name) in __data_OFFICE_NAMES().iter() {
        if (name.starts_with(&text) || name.contains(&text)) {
            return Some(code);
        }
    }
    {
        None
    }
}

fn main() {}
