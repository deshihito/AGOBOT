//! オンライン対戦の各ゲーム盤面（原本: web/app/games/<game>/<Game>Client.tsx）。
//!
//! 共通枠組み（OnlineShell / useOnlineRoom）は online_shell / online_room が担い、
//! ここは view.state を読んで盤面 DOM を描くゲーム固有部分だけを持つ。
//! 原本の *Scene3D（three.js）は使わず、各クライアントが WebGL 失敗時に出す
//! 2D フォールバックと同じ DOM 盤面を正とする（2D 実装が無いゲームは
//! 盤面の意味を保つ DOM 表現で代替し、その旨を PORTING-WEB.md に記す）。

use serde_json::Value;
use web_sys::Element;

use crate::online_room::RoomHandle;

pub mod babanuki;
pub mod battleship;
pub mod bombpass;
pub mod burst;
pub mod calcrace;
pub mod cheat;
pub mod connect4;
pub mod countdown;
pub mod daifugo;
pub mod drawguess;
pub mod hagetaka;
pub mod liarsdice;
pub mod majority;
pub mod musicalchairs;
pub mod nanja;
pub mod quizbattle;
pub mod reversi;
pub mod shiritori;
pub mod speed;
pub mod stopbattle;
pub mod territory;
pub mod texas;
pub mod typerace;
pub mod werewolf;
pub mod wordbasket;
pub mod wordwolf;

/// ゲーム盤面の実装契約。
pub trait GameBoard {
    /// 対戦中/終了のビューが届くたびに呼ばれる。area の中身を view から描き直す。
    /// 入力途中のテキスト等を壊さないよう、必要な盤面だけが工夫する。
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle);

    /// 250ms 間隔のティック（残り時間表示の更新用）。既定は何もしない。
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {}

    /// ルーム作成オプションの UI を差し込む（daifugo / werewolf / wordwolf）。
    fn create_options(&mut self, _container: &Element, _room: &RoomHandle) {}

    /// 作成時に送る options の現在値。
    fn create_options_value(&self) -> Option<Value> {
        None
    }
}

/// ゲームの表示情報（原本の各 *Client.tsx が OnlineShell へ渡す props）。
pub struct GameMeta {
    pub slug: &'static str,
    pub title: &'static str,
    pub min_players: u32,
    pub max_players: u32,
}

/// 全オンラインゲームのメタ情報（原本の OnlineShell props と一致させる）。
pub fn meta(slug: &str) -> Option<GameMeta> {
    let (slug, title, min_players, max_players) = match slug {
        "babanuki" => ("babanuki", "ババ抜き", 2, 4),
        "battleship" => ("battleship", "海戦ゲーム", 2, 2),
        "bombpass" => ("bombpass", "爆弾パス", 2, 8),
        "burst" => ("burst", "バースト", 2, 8),
        "calcrace" => ("calcrace", "計算レース", 2, 8),
        "cheat" => ("cheat", "ブラフ", 3, 6),
        "connect4" => ("connect4", "四目並べ", 2, 2),
        "countdown" => ("countdown", "数字カウントダウン", 2, 6),
        "daifugo" => ("daifugo", "大富豪", 2, 4),
        "drawguess" => ("drawguess", "お絵かき当て", 2, 6),
        "hagetaka" => ("hagetaka", "ハゲタカ", 2, 6),
        "liarsdice" => ("liarsdice", "ライアーズダイス", 2, 6),
        "majority" => ("majority", "多数決ゲーム", 2, 8),
        "musicalchairs" => ("musicalchairs", "椅子取り", 3, 8),
        "nanja" => ("nanja", "ナンジャモンジャ風", 2, 6),
        "quizbattle" => ("quizbattle", "クイズバトル", 2, 4),
        "reversi" => ("reversi", "リバーシ", 2, 2),
        "shiritori" => ("shiritori", "しりとり", 2, 6),
        "speed" => ("speed", "スピード", 2, 2),
        "stopbattle" => ("stopbattle", "ストップウォッチ対戦", 2, 8),
        "territory" => ("territory", "テリトリオ", 2, 2),
        "texas" => ("texas", "テキサスポーカー", 2, 6),
        "typerace" => ("typerace", "タイピングレース", 2, 6),
        "werewolf" => ("werewolf", "人狼", 4, 8),
        "wordbasket" => ("wordbasket", "ワードバスケット", 2, 6),
        "wordwolf" => ("wordwolf", "ワードウルフ", 3, 6),
        _ => return None,
    };
    Some(GameMeta {
        slug,
        title,
        min_players,
        max_players,
    })
}

/// スラッグから盤面を作る。
pub fn create_board(slug: &str) -> Option<Box<dyn GameBoard>> {
    let board: Box<dyn GameBoard> = match slug {
        "babanuki" => Box::new(babanuki::BabanukiBoard::default()),
        "battleship" => Box::new(battleship::BattleshipBoard::default()),
        "bombpass" => Box::new(bombpass::BombPassBoard::default()),
        "burst" => Box::new(burst::BurstBoard::default()),
        "calcrace" => Box::new(calcrace::CalcRaceBoard::default()),
        "cheat" => Box::new(cheat::CheatBoard::default()),
        "connect4" => Box::new(connect4::Connect4Board::default()),
        "countdown" => Box::new(countdown::CountdownBoard::default()),
        "daifugo" => Box::new(daifugo::DaifugoBoard::default()),
        "drawguess" => Box::new(drawguess::DrawGuessBoard::default()),
        "hagetaka" => Box::new(hagetaka::HagetakaBoard::default()),
        "liarsdice" => Box::new(liarsdice::LiarsDiceBoard::default()),
        "majority" => Box::new(majority::MajorityBoard::default()),
        "musicalchairs" => Box::new(musicalchairs::MusicalChairsBoard::default()),
        "nanja" => Box::new(nanja::NanjaBoard::default()),
        "quizbattle" => Box::new(quizbattle::QuizBattleBoard::default()),
        "reversi" => Box::new(reversi::ReversiBoard::default()),
        "shiritori" => Box::new(shiritori::ShiritoriBoard::default()),
        "speed" => Box::new(speed::SpeedBoard::default()),
        "stopbattle" => Box::new(stopbattle::StopBattleBoard::default()),
        "territory" => Box::new(territory::TerritoryBoard::default()),
        "texas" => Box::new(texas::TexasBoard::default()),
        "typerace" => Box::new(typerace::TypeRaceBoard::default()),
        "werewolf" => Box::new(werewolf::WerewolfBoard::default()),
        "wordbasket" => Box::new(wordbasket::WordBasketBoard::default()),
        "wordwolf" => Box::new(wordwolf::WordwolfBoard::default()),
        _ => return None,
    };
    Some(board)
}

/* --- view.state 読み取りの共通小物 --- */

/// view.state（ゲーム固有状態）。対戦開始前は None。
pub fn state(view: &Value) -> Option<&Value> {
    view.get("state").filter(|v| !v.is_null())
}

/// 自分の席番号。
pub fn my_seat(view: &Value) -> i64 {
    view.pointer("/player/seat")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1)
}

/// 席番号からプレイヤー名を引く。
pub fn player_name(view: &Value, seat: i64) -> String {
    if let Some(players) = view.get("players").and_then(|v| v.as_array()) {
        for p in players {
            if p.get("seat").and_then(|v| v.as_i64()) == Some(seat) {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    return name.to_string();
                }
            }
        }
    }
    "?".to_string()
}

/// プレイヤーが CPU 席かどうか（原本 isCpuSeat）。
pub fn is_cpu_seat(view: &Value, seat: i64) -> bool {
    if let Some(cpus) = view.get("cpuSeats").and_then(|v| v.as_array()) {
        if cpus.iter().any(|v| v.as_i64() == Some(seat)) {
            return true;
        }
    }
    if let Some(players) = view.get("players").and_then(|v| v.as_array()) {
        for p in players {
            if p.get("seat").and_then(|v| v.as_i64()) == Some(seat) {
                return p.get("isCpu").and_then(|v| v.as_bool()) == Some(true);
            }
        }
    }
    false
}

/// JSON の数値を i64 で読む（無ければ既定）。
#[allow(dead_code)]
pub fn num(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}

/// JSON の文字列を読む。
#[allow(dead_code)]
pub fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str())
}

/// 現在時刻ミリ秒（Date.now()）。
pub fn now_ms() -> f64 {
    js_sys::Date::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_covers_all_online_games() {
        let slugs = [
            "babanuki",
            "battleship",
            "bombpass",
            "burst",
            "calcrace",
            "cheat",
            "connect4",
            "countdown",
            "daifugo",
            "drawguess",
            "hagetaka",
            "liarsdice",
            "majority",
            "musicalchairs",
            "nanja",
            "quizbattle",
            "reversi",
            "shiritori",
            "speed",
            "stopbattle",
            "territory",
            "texas",
            "typerace",
            "werewolf",
            "wordbasket",
            "wordwolf",
        ];
        assert_eq!(slugs.len(), 26);
        for slug in slugs {
            assert!(meta(slug).is_some(), "{slug}");
            assert!(create_board(slug).is_some(), "{slug}");
        }
        assert!(meta("worldbox").is_none());
    }

    #[test]
    fn view_helpers() {
        let view = serde_json::json!({
            "player": { "seat": 1 },
            "players": [ { "seat": 0, "name": "A" }, { "seat": 1, "name": "B", "isCpu": true } ],
            "cpuSeats": [1],
            "state": null,
        });
        assert_eq!(my_seat(&view), 1);
        assert_eq!(player_name(&view, 0), "A");
        assert_eq!(player_name(&view, 9), "?");
        assert!(is_cpu_seat(&view, 1));
        assert!(!is_cpu_seat(&view, 0));
        assert!(state(&view).is_none());
    }
}
