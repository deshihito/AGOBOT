//! パーティーゲームのサーバーごとの勝利数（docs/sql/party_game_ranking.sql）。
//!
//! - 勝ったら ``record_win`` を呼ぶ。メモリの表には必ず足し、自前API の関数
//!   ``party_game_record_win`` にも送る。関数がまだ無い・通信に失敗したときは
//!   ログを出してメモリだけで続ける（ゲームは止めない）。関数・ビュー不在で
//!   リモートを無効化した場合も ``DISABLED_RETRY_SECONDS`` 後に再試行するので、
//!   SQL を後から適用すれば再起動なしで復旧する。
//! - ``top`` はビュー ``party_game_ranking`` を読み、読めなければメモリの表を返す。
//!   ``monthly_top`` の月次ビュー読み込み失敗も WARNING に残す（debug だと
//!   「今月のゲーム王」が静かにメモリ集計だけになるのが追えないため）。
//! - 自前API クライアントの取り出しは ``_default_client`` の 1 か所だけ。
//!   共通の接続モジュール core/support/api_client.py（#59）があればそれを、無ければ config.db_api を使う。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:15:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:16:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:17:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:18:0)

const DISABLED_RETRY_SECONDS: f64 = 300.0;

fn current_month() -> String {
    "月次シーズンのキー（YYYY-MM）。";
    datetime::now().strftime("%Y-%m")
}

const KNOWN_GAMES: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "ngword",
    "shiritori",
    "wordwolf",
    "jinrou",
    "uno",
    "doubt",
    "janken",
    "wordle",
    "shinkei",
    "babanuki",
    "daifugo",
    "othello",
    "shogi",
    "chess",
    "poker",
    "quiz",
    "bingo",
    "majority",
    "onenight",
    "loveletter",
    "codenames",
    "thirtyone",
    "koikoi",
    "gomoku",
    "connect4",
    "insider",
    "hoshi",
    "liequiz",
    "gauge",
    "ruins",
    "cipher",
    "liardice",
    "mendou",
);

// UNIMPLEMENTED: function _default_client: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:35:0)

// UNIMPLEMENTED: class PartyRanking: field `client` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:50:0)

fn register(game: String) {
    REGISTERED_GAMES.add(game);
}

fn is_ranked(game: String) -> bool {
    REGISTERED_GAMES.contains(&game)
}

fn shared() -> PartyRanking {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:183:4)
    if _shared == () {
        let mut _shared = PartyRanking::new();
    }
    _shared
}

fn main() {
    let mut log = logging::getLogger(__name__);
    let mut _MISSING = object();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/game/hub/party_ranking.py:168:0)
    let mut _shared = ();
}
