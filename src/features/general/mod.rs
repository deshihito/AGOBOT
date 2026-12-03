//! general カテゴリの Discord 配線。
//! 元: core/general/ 配下の各 Cog。ロジックは src/logic/general/ を使う。

pub mod gauge;
// poise の prefix 引数パーサ生成コードが unreachable_code を出すためモジュール単位で許可
#[allow(unreachable_code)]
pub mod ggrks;
pub mod judgement;
pub mod mood;
pub mod omikuji;
pub mod story54;

use crate::features::{Data, Error};

/// general カテゴリの poise コマンド一覧（main.rs の登録用）。
pub fn commands() -> Vec<poise::Command<Data, Error>> {
    vec![
        omikuji::omikuji(),
        ggrks::ggrks(),
        judgement::judgement(),
        mood::mood(),
        gauge::gauge(),
        story54::story54(),
    ]
}
