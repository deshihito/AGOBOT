//! game カテゴリの Discord 配線。
//! 元: core/game/ 配下の各 Cog。ロジックは src/logic/game/ を使う。
//!
//! Python 版の各ゲームは /game ハブの `start_recruit(interaction)` から
//! 起動する。AGOBOT ではハブ未配線のため、各ゲームのスラッシュコマンド
//! から同じ進行を起動する形にしている（ハブ配線時に差し替える）。

pub mod babanuki;
pub mod bingo;
pub mod board;
pub mod card_image;
pub mod chess;
pub mod cipher;
pub mod clan;
pub mod codenames;
pub mod connect4;
pub mod daifugo;
pub mod doubt;
pub mod flash;
pub mod gacha;
pub mod gambling;
pub mod game2048;
pub mod giveaway;
pub mod gomoku;
pub mod guess;
pub mod hanabi;
pub mod highlow;
pub mod hoshi;
pub mod hub;
pub mod hub_guides;
pub mod insider;
pub mod ito;
pub mod janken;
pub mod jinrou;
pub mod justone;
pub mod koikoi;
pub mod liardice;
pub mod liequiz;
pub mod lobby;
pub mod loveletter;
pub mod majority;
pub mod mendou;
pub mod minesweeper;
pub mod ngword;
pub mod nonogram;
pub mod nyokki;
pub mod onenight;
pub mod othello;
pub mod party;
pub mod poker;
pub mod quiz;
pub mod rta;
pub mod ruins;
pub mod shinkei;
pub mod shiritori;
pub mod shogi;
pub mod sudoku;
pub mod thirtyone;
pub mod trpg;
pub mod twochoice;
pub mod uno;
pub mod wallet;
pub mod wirecut;
pub mod wordle;
pub mod wordwolf;
pub mod yotsuba;
pub mod zeta;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::{Data, Error};

/// game カテゴリの poise コマンド一覧（main.rs の登録用）。
pub fn commands() -> Vec<poise::Command<Data, Error>> {
    vec![
        hub::game(),
        giveaway::giveaway_command(),
        bingo::bingo(),
        ngword::ngword(),
        trpg::trpg(),
        rta::bumprta(),
        janken::janken(),
        jinrou::jinrou(),
        highlow::highlow(),
        twochoice::twochoice(),
        guess::guess(),
        gambling::slot(),
        gambling::double_up(),
        gambling::blackjack(),
        gambling::gamble_dice(),
        gambling::bj_duel(),
        shinkei::shinkei(),
        gomoku::gomoku(),
        connect4::connect4(),
        othello::othello(),
        minesweeper::minesweeper(),
        sudoku::sudoku(),
        game2048::game2048(),
        hanabi::hanabi(),
        koikoi::koikoi(),
        babanuki::babanuki(),
        doubt::doubt(),
        codenames::codenames(),
        liardice::liardice(),
        mendou::mendou(),
        uno::uno(),
        daifugo::daifugo(),
        majority::majority(),
        ito::ito(),
        thirtyone::thirtyone(),
        liequiz::liequiz(),
        justone::justone(),
        insider::insider(),
        onenight::onenight(),
        loveletter::loveletter(),
        wordwolf::wordwolf(),
        quiz::quiz(),
        poker::poker(),
        shogi::shogi(),
        chess::chess(),
        wordle::wordle(),
        cipher::cipher(),
        wirecut::wirecut(),
        nyokki::nyokki(),
        yotsuba::yotsuba(),
        ruins::ruins(),
        hoshi::hoshi(),
        shiritori::shiritori(),
        nonogram::nonogram(),
        flash::flash(),
    ]
}

/// 配線層のデータ保存先（Python 版 data_paths.data_path 相当）。
/// 環境変数 AGOBOT_DATA_DIR があればそこ、無ければ ./data 配下。
/// ファイル名は Python 版と同じものを使う。
pub fn data_file(filename: &str) -> PathBuf {
    match std::env::var_os("AGOBOT_DATA_DIR") {
        Some(dir) => PathBuf::from(dir).join(filename),
        None => PathBuf::from("data").join(filename),
    }
}

/// 現在時刻（Unix 秒、f64）。Python 版 time.time() 相当。
pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// メンション列（Python 版 `" ".join(f"<@{p}>")` と同じ並び）。
pub fn mentions(players: &[u64]) -> String {
    players
        .iter()
        .map(|p| format!("<@{p}>"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 逮捕中ならマネー系操作のブロック文を返す（E-7 の二層防御で使う）。
/// 元: core/game/hub/prison.py の block_message。
/// 牢獄ストア自体の配線（逮捕の発生源）は別機能側の責務で、ここでは
/// Data の PrisonStore を参照するだけ。
pub fn prison_block(data: &Data, user_id: u64) -> Option<String> {
    let mut store = data.prison.lock().unwrap();
    crate::logic::game::hub::prison::block_message(&mut store, user_id as i64, now_epoch())
}

/// party_ranking 用の当月キー（JST の年月、Python 版 month_key と同形式）。
pub fn current_month_key() -> String {
    let (year, month) = jst_year_month(now_epoch());
    crate::logic::game::hub::party_ranking::month_key(year, month)
}

/// Unix 秒から JST の (年, 月) を求める（+09:00 固定。暦変換は civil 方式）。
pub fn jst_year_month(epoch_secs: f64) -> (i64, u32) {
    let jst = epoch_secs as i64 + 9 * 3600;
    let days = jst.div_euclid(86_400);
    // Howard Hinnant の civil_from_days（1970-01-01 起点）。
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    (year, month as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jst_year_month_boundaries() {
        // 1970-01-01T00:00:00Z → JST 1970-01-01 09:00
        assert_eq!(jst_year_month(0.0), (1970, 1));
        // 2024-12-31T15:59:59Z → JST 2025-01-01 00:59:59（月を跨ぐ）
        assert_eq!(jst_year_month(1_735_660_799.0), (2025, 1));
        // 2024-12-31T14:59:59Z → JST 2024-12-31 23:59:59
        assert_eq!(jst_year_month(1_735_657_199.0), (2024, 12));
        // 2025-06-15T00:00:00Z → JST 2025-06
        assert_eq!(jst_year_month(1_749_945_600.0), (2025, 6));
    }

    #[test]
    fn month_key_format() {
        assert_eq!(
            crate::logic::game::hub::party_ranking::month_key(2025, 6),
            "2025-06"
        );
    }
}
