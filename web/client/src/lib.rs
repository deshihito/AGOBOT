//! AGOBOT Web のクライアント（WASM）。
//!
//! サーバー描画済みのページへ対話処理だけを足すプログレッシブ・
//! エンハンスメント方式。原本（deshihito/BOT の web/）の 'use client'
//! コンポーネントと 1:1 に対応するモジュールを並べ、各モジュールは
//! 自分の対象要素がページに無ければ何もしない。

mod admin_ads;
mod ads;
mod ads_core;
mod balku;
mod balku_art;
mod banner;
mod bgcut;
mod bgcut_core;
mod bgcut_encode;
mod coder;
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
mod one_prompter;
mod online_games;
mod online_room;
mod online_shell;
mod op_menu;
mod prompter_core;
mod settings_form;
mod sound;
mod status_charts;
mod util;
mod viewslopper;
mod vs_core;
mod vs_history;
mod vs_result;
#[allow(dead_code)] // chat.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_chat;
mod wb_daynight;
#[allow(dead_code)] // lobby-discovery.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_discovery;
mod wb_fx;
mod wb_instances;
#[allow(dead_code)] // items.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_items;
mod wb_lobby;
mod wb_lobby_data;
mod wb_mapgen;
#[allow(dead_code)]
// mobs.ts / mob-behavior.ts / combat.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_mobs;
mod wb_move;
mod wb_nations;
mod wb_objects;
#[allow(dead_code)] // WorldBox*Panel.tsx 群の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_panels;
#[allow(dead_code)] // party.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_party;
mod wb_presence;
#[allow(dead_code)] // profile.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_profile;
#[allow(dead_code)]
// roles.ts / achievements.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_roles;
mod wb_save;
#[allow(dead_code)] // shops.ts / market.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_shops;
#[allow(dead_code)] // sound.ts の全 API を忠実移植したため UI 未使用の公開面を含む
mod wb_sound;
mod wb_stamina;
mod wb_textures;
mod wb_tiles;
mod worldbox;

use wasm_bindgen::prelude::*;

/// ページ読み込み時に全モジュールの初期化を試みる。
#[wasm_bindgen(start)]
pub fn main() {
    banner::init();
    ads::init();
    admin_ads::init();
    coder::init();
    bgcut::init();
    home_intro::init();
    op_menu::init();
    one_prompter::init();
    viewslopper::init();
    vs_history::init();
    games_grid::init();
    status_charts::init();
    settings_form::init();
    worldbox::init();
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
