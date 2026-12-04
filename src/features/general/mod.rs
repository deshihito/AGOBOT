//! general カテゴリの Discord 配線。
//! 元: core/general/ 配下の各 Cog。ロジックは src/logic/general/ を使う。

#[allow(unreachable_code)]
pub mod ai;
pub mod ai_client;
pub mod circulation;
pub mod econ;
pub mod exp;
pub mod gauge;
// poise の prefix 引数パーサ生成コードが unreachable_code を出すためモジュール単位で許可
#[allow(unreachable_code)]
pub mod ggrks;
pub mod items;
pub mod judgement;
pub mod lottery;
pub mod market;
pub mod mining;
pub mod miq;
pub mod money_panel;
pub mod mood;
pub mod omikuji;
pub mod panel;
pub mod pay;
pub mod story54;
pub mod workshop;

use crate::features::{Data, Error};

/// general カテゴリの poise コマンド一覧（main.rs の登録用）。
pub fn commands() -> Vec<poise::Command<Data, Error>> {
    vec![
        ai::ai_command(),
        omikuji::omikuji(),
        ggrks::ggrks(),
        judgement::judgement(),
        mood::mood(),
        gauge::gauge(),
        story54::story54(),
        items::items(),
        workshop::workshop(),
        workshop::craft(),
        market::market(),
        circulation::steal(),
        pay::pay(),
        money_panel::money(),
        panel::general(),
        exp::exp(),
        exp::exp_ranking(),
        miq::miq_context(),
        miq::miq_create(),
        miq::miq_settings(),
        miq::miq_refuse(),
    ]
}
