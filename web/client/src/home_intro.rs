//! ホームの導入演出（原本: web/app/HomeIntro.tsx）。
//!
//! サーバーが brand 段階のオーバーレイを描画し、ここが段階遷移・スキップ・
//! セッション内1回だけの制御を担う。タイマーと段階は原本どおり:
//! brand →（1500ms）→ tagline →（3200ms）→ leaving →（3900ms）→ done。
//! クリック/キー入力で leaving へ即スキップし、380ms 後に消える。

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::Element;

use crate::util::{document, query, window};

const SEEN_KEY: &str = "agobot-home-intro-seen-v1";

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Brand,
    Tagline,
    Leaving,
    Done,
}

struct Intro {
    overlay: Element,
    stage: Stage,
    timers: Vec<i32>,
    original_overflow: String,
}

thread_local! {
    static INTRO: RefCell<Option<Rc<RefCell<Intro>>>> = const { RefCell::new(None) };
}

fn set_stage(state: &Rc<RefCell<Intro>>, stage: Stage) {
    let mut intro = state.borrow_mut();
    intro.stage = stage;
    let overlay = intro.overlay.clone();
    match stage {
        Stage::Brand => {}
        Stage::Tagline => {
            if let Some(brand) = query(&overlay, ".home-intro-brand") {
                brand.class_list().remove_1("home-intro-show").ok();
            }
            if let Some(tagline) = query(&overlay, ".home-intro-tagline") {
                tagline.class_list().add_1("home-intro-show").ok();
            }
        }
        Stage::Leaving => {
            overlay.class_list().add_1("home-intro-leaving").ok();
        }
        Stage::Done => {
            // 背景スクロールの復帰（原本の effect クリーンアップ相当）。
            if let Some(body) = document().body() {
                let _ = body
                    .style()
                    .set_property("overflow", &intro.original_overflow);
            }
            overlay.remove();
        }
    }
}

fn clear_timers(state: &Rc<RefCell<Intro>>) {
    let timers = std::mem::take(&mut state.borrow_mut().timers);
    for id in timers {
        window().clear_timeout_with_handle(id);
    }
}

fn schedule(state: &Rc<RefCell<Intro>>, delay: i32, stage: Stage) {
    let captured = state.clone();
    let closure = Closure::once_into_js(move || {
        set_stage(&captured, stage);
    });
    if let Ok(id) = window().set_timeout_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        delay,
    ) {
        state.borrow_mut().timers.push(id);
    }
}

fn skip(state: Rc<RefCell<Intro>>) {
    if state.borrow().stage == Stage::Done {
        return;
    }
    clear_timers(&state);
    set_stage(&state, Stage::Leaving);
    schedule(&state, 380, Stage::Done);
}

pub fn init() {
    let Some(overlay) = crate::util::query_doc(".home-intro") else {
        return;
    };
    let win = window();

    // 同一セッションで見たことがある、またはモーション軽減なら出さない。
    let seen = win
        .session_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item(SEEN_KEY).ok().flatten())
        .as_deref()
        == Some("1");
    let reduced = win
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|list| list.matches());
    if seen || reduced {
        overlay.remove();
        return;
    }
    if let Ok(Some(storage)) = win.session_storage() {
        let _ = storage.set_item(SEEN_KEY, "1");
    }

    let original_overflow = document()
        .body()
        .map(|body| {
            body.style()
                .get_property_value("overflow")
                .unwrap_or_default()
        })
        .unwrap_or_default();
    if let Some(body) = document().body() {
        let _ = body.style().set_property("overflow", "hidden");
    }

    let state = Rc::new(RefCell::new(Intro {
        overlay,
        stage: Stage::Brand,
        timers: Vec::new(),
        original_overflow,
    }));
    INTRO.with(|slot| *slot.borrow_mut() = Some(state.clone()));

    schedule(&state, 1500, Stage::Tagline);
    schedule(&state, 3200, Stage::Leaving);
    schedule(&state, 3900, Stage::Done);

    let skip_state = state.clone();
    let on_skip = Closure::wrap(Box::new(move |_event: web_sys::Event| {
        skip(skip_state.clone());
    }) as Box<dyn FnMut(web_sys::Event)>);
    let target: &web_sys::EventTarget = win.as_ref();
    let _ =
        target.add_event_listener_with_callback("pointerdown", on_skip.as_ref().unchecked_ref());
    let _ = target.add_event_listener_with_callback("keydown", on_skip.as_ref().unchecked_ref());
    on_skip.forget();
}
