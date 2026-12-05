//! DOM 操作と数値整形の小物。原本の各クライアントコンポーネントが
//! 個別に持っていた処理の共通分。

use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Window};

pub fn window() -> Window {
    web_sys::window().expect("window はブラウザ内でのみ存在する")
}

pub fn document() -> Document {
    window()
        .document()
        .expect("document はブラウザ内でのみ存在する")
}

/// セレクタに一致する最初の要素。
pub fn query(root: &Element, selector: &str) -> Option<Element> {
    root.query_selector(selector).ok().flatten()
}

/// セレクタに一致する全要素。
pub fn query_all(root: &Element, selector: &str) -> Vec<Element> {
    let mut out = Vec::new();
    if let Ok(list) = root.query_selector_all(selector) {
        for i in 0..list.length() {
            if let Some(node) = list.item(i) {
                if let Ok(el) = node.dyn_into::<Element>() {
                    out.push(el);
                }
            }
        }
    }
    out
}

/// document 全体から探す。
pub fn query_doc(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

pub fn query_all_doc(selector: &str) -> Vec<Element> {
    let body = document()
        .body()
        .expect("body")
        .dyn_into::<Element>()
        .expect("body は Element");
    query_all(&body, selector)
}

/// HTML エスケープ（原本 React の自動エスケープ相当）。
pub fn esc_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

/// 数値の桁区切り（原本 `toLocaleString("ja-JP")` 相当）。
pub fn fmt_num(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// JS の `Number.prototype.toFixed(1)` 相当（チャートのポップアップ用）。
pub fn fmt_fixed1(value: f64) -> String {
    format!("{value:.1}")
}

/// 要素の表示/非表示（原本 React の条件付き描画の代替。サーバー描画済み DOM を
/// 状態に応じて出し分ける）。
pub fn set_visible(el: &Element, visible: bool) {
    if let Ok(html) = el.clone().dyn_into::<web_sys::HtmlElement>() {
        let style = html.style();
        if visible {
            let _ = style.remove_property("display");
        } else {
            let _ = style.set_property("display", "none");
        }
    }
}

/// `<script type="application/json">` の中身を読む。
pub fn script_json(el: &Element) -> Option<serde_json::Value> {
    let text = el.text_content()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_num_groups() {
        assert_eq!(fmt_num(0), "0");
        assert_eq!(fmt_num(1234567), "1,234,567");
        assert_eq!(fmt_num(-12345), "-12,345");
    }

    #[test]
    fn fmt_fixed1_rounds() {
        assert_eq!(fmt_fixed1(99.95), "100.0");
        assert_eq!(fmt_fixed1(85.04), "85.0");
    }
}
