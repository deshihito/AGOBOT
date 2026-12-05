//! ビルド帯（原本: web/app/BuildStatusBanner.tsx + lib/build-status.ts +
//! lib/poll-guard.ts）。
//!
//! /api/build-status を15秒間隔でポーリングし、ビルド中だけ共通クロームの
//! ヘッダー直後へ帯を出す。初期状態は非表示（原本の useState(null) と同じ）。
//! 分離画面（共通クロームなし＝header 要素なし）では動かない。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{RequestCache, RequestInit};

use crate::util::{document, esc_html, query_doc, window};

/// 原本 lib/build-status.ts の BUILDING_STALE_MS。
const BUILDING_STALE_MS: f64 = 30.0 * 60.0 * 1000.0;
/// 原本 BuildStatusBanner.tsx の POLL_MS。
const POLL_MS: i32 = 15_000;
/// 原本 lib/build-status.ts の GITHUB_REPO_URL。
const GITHUB_REPO_URL: &str = "https://github.com/deshihito/BOT";

/// 原本 lib/poll-guard.ts の createPollGuard。
/// 進行中の取得がある間は次の取得を始めず、古いレスポンスは適用しない。
#[derive(Default)]
pub struct PollGuard {
    seq: u32,
    in_flight: bool,
}

impl PollGuard {
    pub fn begin(&mut self, force: bool) -> Option<u32> {
        if self.in_flight && !force {
            return None;
        }
        self.in_flight = true;
        self.seq += 1;
        Some(self.seq)
    }

    pub fn is_current(&self, ticket: u32) -> bool {
        ticket == self.seq
    }

    pub fn end(&mut self, ticket: u32) {
        if ticket == self.seq {
            self.in_flight = false;
        }
    }
}

/// 原本 lib/build-status.ts の isActivelyBuilding。
pub fn is_actively_building(status: &Value, now_ms: f64) -> bool {
    if status.get("state").and_then(|v| v.as_str()) != Some("building") {
        return false;
    }
    let started = status
        .get("started_at")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let started_ms = js_sys::Date::parse(started);
    if started_ms.is_nan() {
        return false;
    }
    now_ms - started_ms <= BUILDING_STALE_MS
}

/// 帯の HTML（原本 BuildStatusBanner の JSX と同じ構造）。
pub fn banner_html(status: &Value) -> String {
    let prs = status
        .get("prs")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut text = String::new();
    if prs.is_empty() {
        text.push_str("新しいバージョンをビルド中…");
    } else {
        for (i, pr) in prs.iter().enumerate() {
            if i > 0 {
                text.push('・');
            }
            let number = pr.get("number").and_then(|v| v.as_i64()).unwrap_or(0);
            text.push_str(&format!(
                "<a href=\"{GITHUB_REPO_URL}/pull/{number}\" target=\"_blank\" rel=\"noreferrer\">PR #{number}</a>"
            ));
        }
        text.push_str(" をビルド中…");
    }
    if let Some(first) = prs.iter().find(|pr| {
        pr.get("title")
            .and_then(|v| v.as_str())
            .is_some_and(|t| !t.is_empty())
    }) {
        let title = first.get("title").and_then(|v| v.as_str()).unwrap_or("");
        text.push_str(&format!(
            "<span class=\"build-banner-title\">{}</span>",
            esc_html(title)
        ));
    }
    format!(
        "<div class=\"build-banner-inner\"><span class=\"build-banner-dot\" aria-hidden=\"true\"></span><p class=\"build-banner-text\">{text}</p></div>"
    )
}

struct BannerState {
    guard: PollGuard,
    status: Option<Value>,
}

thread_local! {
    static STATE: RefCell<Option<Rc<RefCell<BannerState>>>> = const { RefCell::new(None) };
}

fn render(state: &BannerState) {
    let doc = document();
    let existing = query_doc(".build-banner");
    let active = state
        .status
        .as_ref()
        .is_some_and(|s| is_actively_building(s, js_sys::Date::now()));
    if !active {
        if let Some(el) = existing {
            el.remove();
        }
        return;
    }
    let status = state.status.as_ref().expect("active なら status あり");
    match existing {
        Some(el) => {
            el.set_inner_html(&banner_html(status));
        }
        None => {
            // ヘッダーの直後（原本 layout.tsx の並び）へ差し込む。
            let Some(header) = query_doc("header") else {
                return;
            };
            let Ok(div) = doc.create_element("div") else {
                return;
            };
            div.set_class_name("build-banner");
            div.set_attribute("role", "status").ok();
            div.set_inner_html(&banner_html(status));
            if let Some(parent) = header.parent_node() {
                let _ = parent.insert_before(&div, header.next_sibling().as_ref());
            }
        }
    }
}

/// HTTP エラー（状態据え置き）と通信例外（状態クリア）を分けるための結果。
enum LoadOutcome {
    /// 取得成功（status は null のこともある）。
    Loaded(Option<Value>),
    /// res.ok でない。原本は状態を変えない。
    HttpError,
    /// 例外。原本は setStatus(null) する。
    Failed,
}

async fn load_once() -> LoadOutcome {
    // fetch_status は !ok と例外をどちらも Err にしてしまうため、ここでは
    // response.ok を見られる形で取り直す。
    let init = RequestInit::new();
    init.set_cache(RequestCache::NoStore);
    let promise = window().fetch_with_str_and_init("/api/build-status", &init);
    let response = match JsFuture::from(promise).await {
        Ok(v) => match v.dyn_into::<web_sys::Response>() {
            Ok(r) => r,
            Err(_) => return LoadOutcome::Failed,
        },
        Err(_) => return LoadOutcome::Failed,
    };
    if !response.ok() {
        return LoadOutcome::HttpError;
    }
    let text = match response.text() {
        Ok(p) => match JsFuture::from(p).await {
            Ok(v) => v.as_string(),
            Err(_) => return LoadOutcome::Failed,
        },
        Err(_) => return LoadOutcome::Failed,
    };
    let Some(text) = text else {
        return LoadOutcome::Failed;
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(data) => LoadOutcome::Loaded(match data.get("status") {
            Some(Value::Null) | None => None,
            Some(other) => Some(other.clone()),
        }),
        Err(_) => LoadOutcome::Failed,
    }
}

fn load(state: Rc<RefCell<BannerState>>) {
    let ticket = {
        let mut guard = state.borrow_mut();
        guard.guard.begin(false)
    };
    let Some(ticket) = ticket else {
        return;
    };
    spawn_local(async move {
        let outcome = load_once().await;
        {
            let mut guard = state.borrow_mut();
            if guard.guard.is_current(ticket) {
                match outcome {
                    LoadOutcome::Loaded(status) => guard.status = status,
                    LoadOutcome::Failed => guard.status = None,
                    LoadOutcome::HttpError => {}
                }
                render(&guard);
            }
            guard.guard.end(ticket);
        }
    });
}

pub fn init() {
    // 共通クロームがあるページだけ（原本は SiteChrome 内に置かれる）。
    if query_doc("header").is_none() {
        return;
    }
    let state = Rc::new(RefCell::new(BannerState {
        guard: PollGuard::default(),
        status: None,
    }));
    STATE.with(|slot| *slot.borrow_mut() = Some(state.clone()));

    load(state.clone());
    let tick = Closure::wrap(Box::new(move || {
        load(state.clone());
    }) as Box<dyn FnMut()>);
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        POLL_MS,
    );
    tick.forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn poll_guard_blocks_overlap() {
        let mut guard = PollGuard::default();
        let first = guard.begin(false).unwrap();
        assert!(guard.begin(false).is_none());
        let forced = guard.begin(true).unwrap();
        assert!(!guard.is_current(first));
        assert!(guard.is_current(forced));
        guard.end(first);
        assert!(guard.begin(false).is_none());
        guard.end(forced);
        assert!(guard.begin(false).is_some());
    }

    #[test]
    fn banner_html_lists_prs() {
        let status = json!({
            "state": "building",
            "prs": [
                { "number": 12, "title": "Fix A" },
                { "number": 13, "title": "" }
            ]
        });
        let html = banner_html(&status);
        assert!(html.contains("PR #12"));
        assert!(html.contains("・"));
        assert!(html.contains("PR #13"));
        assert!(html.contains("build-banner-title\">Fix A<"));
    }

    #[test]
    fn banner_html_no_prs() {
        let status = json!({ "state": "building", "prs": [] });
        assert!(banner_html(&status).contains("新しいバージョンをビルド中…"));
    }
}
