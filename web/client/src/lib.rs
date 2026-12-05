//! AGOBOT Web のクライアント（WASM）。
//!
//! サーバー描画済みのページへ対話処理だけを足すプログレッシブ・
//! エンハンスメント方式。原本（deshihito/BOT の web/）の 'use client'
//! コンポーネントと 1:1 に対応するモジュールを並べ、各モジュールは
//! 自分の対象要素がページに無ければ何もしない。

mod balku;
mod balku_art;
mod banner;
mod dom;
#[allow(deprecated)]
// web-sys の Canvas 系 setter は現行 API でも同名が正（移植コードのため一括許可）
mod dreaming;
#[allow(dead_code)] // dreaming-model.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod dreaming_model;
mod games_grid;
mod home_intro;
mod lll;
mod lll_sound;
mod net;
mod online_games;
mod online_room;
mod online_shell;
mod settings_form;
mod sound;
mod status_charts;
mod util;

use wasm_bindgen::prelude::*;

/// ページ読み込み時に全モジュールの初期化を試みる。
#[wasm_bindgen(start)]
pub fn main() {
    banner::init();
    home_intro::init();
    games_grid::init();
    status_charts::init();
    settings_form::init();
    sound::init();
    // オンライン対戦の各ゲーム詳細ページ（data-online-game="<slug>"）
    for el in util::query_all_doc("[data-online-game]") {
        if let Some(slug) = el.get_attribute("data-online-game") {
            online_shell::mount(&el, &slug);
        }
    }
    // 専用クライアントを持つゲーム詳細ページ（data-game-client="<slug>"）
    for el in util::query_all_doc("[data-game-client]") {
        match el.get_attribute("data-game-client").as_deref() {
            Some("balku") => balku::mount(&el),
            Some("dreaming") => dreaming::mount(&el),
            Some("lll") => lll::mount(&el),
            _ => {}
        }
    }
}
