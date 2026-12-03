//! 経済系 cog 群の共通ボイラープレートのうち純粋な部分。
//! 元: core/general/economy_helpers.py
//!
//! 取引履歴の記録（DB）と WalletCog の取得は配線側の責務として
//! 対象外。アイテム名解決とトークン量整形だけを移植する
//! （アイテム定義の正は general/items の移植）。

use crate::logic::general::items::item_def;

/// アイテム ID から表示名を引く（Python 版 item_name）。
/// 定義が無ければ ID そのものを返す。
pub fn item_name(item_id: &str) -> String {
    match item_def(item_id) {
        Some(definition) => definition.name.to_string(),
        None => item_id.to_string(),
    }
}

/// トークン量の整形（Python 版 fmt_tokens: f"{amount:,.2f}"）。
/// 3桁区切り＋小数2桁。丸めは Python の書式化と同じく
/// 2進表現に対する正しい丸め（Rust の {:.2} と一致する）。
pub fn fmt_tokens(amount: f64) -> String {
    let raw = format!("{amount:.2}");
    let (sign, body) = match raw.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", raw.as_str()),
    };
    let (int_part, frac_part) = match body.split_once('.') {
        Some((int_part, frac_part)) => (int_part, Some(frac_part)),
        None => (body, None),
    };
    // 整数部が数字列でない場合（inf / NaN）はそのまま返す。
    if int_part.is_empty() || !int_part.chars().all(|c| c.is_ascii_digit()) {
        return raw;
    }
    let mut grouped = String::new();
    for (index, ch) in int_part.chars().enumerate() {
        if index > 0 && (int_part.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    match frac_part {
        Some(frac_part) => format!("{sign}{grouped}.{frac_part}"),
        None => format!("{sign}{grouped}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_tokens_matches_python() {
        // オラクル（原本実行）で採取した8ケース。
        let cases = [
            (0.0, "0.00"),
            (1.0, "1.00"),
            (1234.5, "1,234.50"),
            (1234567.891, "1,234,567.89"),
            (-42.5, "-42.50"),
            (0.125, "0.12"),
            (2.675, "2.67"),
            (1000000.0, "1,000,000.00"),
        ];
        for (input, expected) in cases {
            assert_eq!(fmt_tokens(input), expected, "input={input}");
        }
    }

    #[test]
    fn item_name_falls_back_to_id() {
        // items 側の定義（原本 ITEM_DEFS の先頭）。
        assert_eq!(item_name("scrap"), "スクラップ");
        assert_eq!(item_name("unknown_item_xyz"), "unknown_item_xyz");
    }
}
