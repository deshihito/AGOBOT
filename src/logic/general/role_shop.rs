//! 有期限ロールショップの商品ヘルパーと付与期限の計算。
//! 元: core/general/role_shop/role_shop.py
//!
//! 商品の保存先（guild_settings の section）と期限の保存
//! （RoleShopStore の JSON 入出力）、コインの支払いとロールの付け外しは
//! 対象外。ここに置くのは section dict に対する純粋ヘルパーと、
//! 期限の延長計算だけ。時刻は Python 版の datetime の代わりに UNIX 秒。

use std::collections::BTreeMap;

/// guild_settings の section 名。
pub const SECTION: &str = "role_shop";

/// 1ギルドに登録できる商品の上限。
pub const MAX_ITEMS_PER_GUILD: usize = 10;

/// 期間（日数）の範囲。
pub const MIN_DAYS: i64 = 1;
pub const MAX_DAYS: i64 = 365;

/// 価格（AGO）の下限。
pub const MIN_PRICE: i64 = 1;

/// transaction_history の理由コード。
pub const HISTORY_REASON: &str = "role_buy";

/// ユーザー向け文言を持つロールショップのエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleShopError(pub String);

impl std::fmt::Display for RoleShopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for RoleShopError {}

/// section の生エントリ。None は壊れた値（Python 版が読み飛ばす対象）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProductEntry {
    pub price: Option<i64>,
    pub days: Option<i64>,
}

/// section の items（キー = ロールID文字列）。
pub type SectionItems = BTreeMap<String, ProductEntry>;

/// 検証済みの商品。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Product {
    pub role_id: u64,
    pub price: i64,
    pub days: i64,
}

/// 登録済み商品を価格順に返す（壊れたエントリは読み飛ばす）。
/// 同価格ではロールID順（Python 版 sorted の (price, role_id)）。
pub fn products(items: &SectionItems) -> Vec<Product> {
    let mut result = Vec::new();
    for (role_id, entry) in items {
        let (Ok(role_id), Some(price), Some(days)) =
            (role_id.parse::<u64>(), entry.price, entry.days)
        else {
            continue;
        };
        result.push(Product {
            role_id,
            price,
            days,
        });
    }
    result.sort_by_key(|p| (p.price, p.role_id));
    result
}

/// ロールIDから商品を引く。
pub fn find_product(items: &SectionItems, role_id: u64) -> Option<Product> {
    products(items).into_iter().find(|p| p.role_id == role_id)
}

/// 商品を登録/更新した新しい items を返す（検証つき、入力は変更しない）。
pub fn with_product(
    items: &SectionItems,
    role_id: u64,
    price: i64,
    days: i64,
) -> Result<SectionItems, RoleShopError> {
    if price < MIN_PRICE {
        return Err(RoleShopError(format!(
            "価格は {} AGO 以上にしてください。",
            comma_separated(MIN_PRICE)
        )));
    }
    if !(MIN_DAYS..=MAX_DAYS).contains(&days) {
        return Err(RoleShopError(format!(
            "期間は {MIN_DAYS}〜{MAX_DAYS} 日で指定してください。"
        )));
    }
    let current = products(items);
    if find_product(items, role_id).is_none() && current.len() >= MAX_ITEMS_PER_GUILD {
        return Err(RoleShopError(format!(
            "登録できる商品は {MAX_ITEMS_PER_GUILD} 件までです。"
        )));
    }
    let mut next = items.clone();
    next.insert(
        role_id.to_string(),
        ProductEntry {
            price: Some(price),
            days: Some(days),
        },
    );
    Ok(next)
}

/// 商品を取り除いた新しい items を返す（入力は変更しない）。
pub fn without_product(items: &SectionItems, role_id: u64) -> SectionItems {
    let mut next = items.clone();
    next.remove(&role_id.to_string());
    next
}

/// 数値をカンマ区切りにする（Python の f"{n:,}" 相当）。
fn comma_separated(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// 付与の新しい期限（UNIX秒）。再購入は現在の期限から延長する。
/// 期限切れ・未付与なら now が起点（Python 版 RoleShopStore.grant）。
pub fn extended_grant_until(current_until: Option<i64>, now: i64, days: i64) -> i64 {
    let base = match current_until {
        Some(until) if until > now => until,
        _ => now,
    };
    base + days * 86_400
}

/// 期限が切れているか（until <= now で切れ。Python 版の lazy 判定）。
pub fn grant_expired(until: i64, now: i64) -> bool {
    until <= now
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SectionItems {
        // Python オラクルと同じ入力（壊れたエントリ "bad" を含む）。
        let mut items = SectionItems::new();
        items.insert(
            "200".into(),
            ProductEntry {
                price: Some(500),
                days: Some(30),
            },
        );
        items.insert(
            "100".into(),
            ProductEntry {
                price: Some(300),
                days: Some(7),
            },
        );
        items.insert(
            "bad".into(),
            ProductEntry {
                price: None,
                days: Some(1),
            },
        );
        items.insert(
            "300".into(),
            ProductEntry {
                price: Some(300),
                days: Some(1),
            },
        );
        items
    }

    #[test]
    fn products_sorted_and_skip_broken() {
        // Python 実測: 価格順→同価格はID順、壊れたエントリは除外。
        let list = products(&sample());
        assert_eq!(
            list,
            vec![
                Product {
                    role_id: 100,
                    price: 300,
                    days: 7
                },
                Product {
                    role_id: 300,
                    price: 300,
                    days: 1
                },
                Product {
                    role_id: 200,
                    price: 500,
                    days: 30
                },
            ]
        );
        assert_eq!(find_product(&sample(), 200).unwrap().days, 30);
        assert_eq!(find_product(&sample(), 999), None);
        assert!(products(&SectionItems::new()).is_empty());
    }

    #[test]
    fn with_product_validates_and_keeps_others() {
        let items = sample();
        let next = with_product(&items, 400, 100, 3).unwrap();
        // 既存（壊れたエントリ含む）はそのまま残り、入力は不変。
        assert_eq!(next.len(), 5);
        assert_eq!(
            next.get("bad"),
            Some(&ProductEntry {
                price: None,
                days: Some(1)
            })
        );
        assert_eq!(items.len(), 4);
        // 検証: 価格下限・期間範囲。
        assert_eq!(
            with_product(&items, 400, 0, 3).unwrap_err().0,
            "価格は 1 AGO 以上にしてください。"
        );
        assert_eq!(
            with_product(&items, 400, 100, 0).unwrap_err().0,
            "期間は 1〜365 日で指定してください。"
        );
        assert_eq!(
            with_product(&items, 400, 100, 366).unwrap_err().0,
            "期間は 1〜365 日で指定してください。"
        );
    }

    #[test]
    fn with_product_caps_new_items_at_ten() {
        let mut items = SectionItems::new();
        for i in 0..MAX_ITEMS_PER_GUILD {
            items.insert(
                (1000 + i as u64).to_string(),
                ProductEntry {
                    price: Some(10),
                    days: Some(1),
                },
            );
        }
        // 11件目の新規登録は不可。既存の更新は可。
        assert_eq!(
            with_product(&items, 9999, 10, 1).unwrap_err().0,
            "登録できる商品は 10 件までです。"
        );
        assert!(with_product(&items, 1000, 20, 2).is_ok());
    }

    #[test]
    fn without_product_removes_only_target() {
        let items = sample();
        let next = without_product(&items, 100);
        assert_eq!(next.len(), 3);
        assert!(!next.contains_key("100"));
        assert!(next.contains_key("bad"));
        // 存在しないIDでも壊れない。
        assert_eq!(without_product(&items, 999).len(), 4);
    }

    #[test]
    fn grant_extension_from_current_until() {
        let now = 1_700_000_000;
        // 未付与: now + days。
        assert_eq!(extended_grant_until(None, now, 30), now + 30 * 86_400);
        // 有効な期限がある: その期限 + days（延長）。
        assert_eq!(
            extended_grant_until(Some(now + 10 * 86_400), now, 30),
            now + 40 * 86_400
        );
        // 期限切れ: now 起点に戻る。
        assert_eq!(
            extended_grant_until(Some(now - 1), now, 30),
            now + 30 * 86_400
        );
        assert!(grant_expired(now, now));
        assert!(!grant_expired(now + 1, now));
    }
}
