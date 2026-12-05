//! AGOBOT Web のクライアント（WASM）。
//!
//! サーバー描画済みのページへ対話処理だけを足すプログレッシブ・
//! エンハンスメント方式。原本（deshihito/BOT の web/）の 'use client'
//! コンポーネントと 1:1 に対応するモジュールを並べ、各モジュールは
//! 自分の対象要素がページに無ければ何もしない。

mod banner;
mod games_grid;
mod home_intro;
mod settings_form;
mod status_charts;
mod util;
mod wb_daynight;
mod wb_mapgen;
mod wb_move;
mod wb_presence;
mod wb_save;
mod wb_stamina;
mod wb_textures;
mod worldbox;

use wasm_bindgen::prelude::*;

/// ページ読み込み時に全モジュールの初期化を試みる。
#[wasm_bindgen(start)]
pub fn main() {
    banner::init();
    home_intro::init();
    games_grid::init();
    status_charts::init();
    settings_form::init();
    worldbox::init();
}
