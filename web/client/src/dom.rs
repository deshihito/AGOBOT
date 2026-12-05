//! DOM 構築の小物。原本 React の JSX を、要素を作って組み立てる形で置き換える
//! ための共通部品。クラス名とインラインスタイルは原本の表記をそのまま使う。

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use crate::util::document;

/// 要素を作る。
pub fn el(tag: &str) -> Element {
    document()
        .create_element(tag)
        .expect("create_element はブラウザ内で成功する")
}

/// クラス付き要素を作る。
pub fn elc(tag: &str, class: &str) -> Element {
    let e = el(tag);
    if !class.is_empty() {
        e.set_attribute("class", class).ok();
    }
    e
}

/// クラス＋テキスト付き要素を作る。
pub fn elt(tag: &str, class: &str, text: &str) -> Element {
    let e = elc(tag, class);
    e.set_text_content(Some(text));
    e
}

/// インラインスタイル（原本 style={{...}} の cssText 表記）を設定する。
pub fn set_style(e: &Element, css: &str) {
    e.set_attribute("style", css).ok();
}

/// クラス＋スタイル付き要素を作る。
pub fn els(tag: &str, class: &str, css: &str) -> Element {
    let e = elc(tag, class);
    set_style(&e, css);
    e
}

/// ボタンを作る（type="button" 固定。原本の各ボタンと同じ）。
pub fn btn(class: &str, label: &str) -> HtmlButtonElement {
    let b = elc("button", class)
        .dyn_into::<HtmlButtonElement>()
        .expect("button");
    b.set_type("button");
    b.set_text_content(Some(label));
    b
}

/// クリックハンドラを付ける。Closure は要素に紐づけて保持する
/// （要素が破棄されれば一緒に解放されるよう、プロパティへ載せる代わりに
/// addEventListener へ渡し、生存管理は呼び出し側の再描画単位に任せる）。
pub fn on_click<E, F>(target: &E, f: F)
where
    E: AsRef<web_sys::EventTarget>,
    F: FnMut() + 'static,
{
    let closure = Closure::wrap(Box::new(f) as Box<dyn FnMut()>);
    target
        .as_ref()
        .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();
}

/// テキスト入力を作る。
pub fn text_input(class: &str, placeholder: &str) -> HtmlInputElement {
    let input = elc("input", class)
        .dyn_into::<HtmlInputElement>()
        .expect("input");
    input.set_type("text");
    if !placeholder.is_empty() {
        input.set_placeholder(placeholder);
    }
    input
}

/// 複数行入力を作る。
#[allow(dead_code)]
pub fn text_area(class: &str, placeholder: &str) -> HtmlTextAreaElement {
    let area = elc("textarea", class)
        .dyn_into::<HtmlTextAreaElement>()
        .expect("textarea");
    if !placeholder.is_empty() {
        area.set_placeholder(placeholder);
    }
    area
}

/// 子を全て取り除く（再描画の前処理）。
pub fn clear(e: &Element) {
    e.set_inner_html("");
}

/// 要素へ子を追加する。
pub fn push(parent: &Element, child: &Element) {
    parent.append_child(child).ok();
}

/// HtmlElement として style を触るための変換（失敗時は無視）。
#[allow(dead_code)]
pub fn html(e: &Element) -> Option<HtmlElement> {
    e.clone().dyn_into::<HtmlElement>().ok()
}
