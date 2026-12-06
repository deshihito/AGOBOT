//! 大富豪: 場のカードより強いカードを同じ枚数で出していき、早く手札をなくした人ほど上の身分になる。
//!
//! - スラッシュコマンドは増やさず、/game の「大富豪」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 3〜6 人。足りないときは Bot が入る。絵文字は使わず、カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。場のカードと自分の手札は、共通基盤
//!   （core/game/hub/board_image.py）のカード画像でも表示する（テキスト表示は併記）。
//! - 基本ルールだけ: 1 枚・2 枚（ペア）・3 枚・4 枚を同じ数字でそろえて出す。場と同じ枚数で、より強い数字だけ出せる。
//!   強さは 3 が最弱、2 が最強、ジョーカーはさらに強い（ジョーカーは 1 枚出しだけ）。
//!   ほかの全員がパスしたら場を流し、最後に出した人から（上がっていれば次の人から）。
//! - 4 枚出しで革命（数字の強さが逆になる。ジョーカーはいつでも最強）。もう一度 4 枚出しで戻る。
//! - 出すカードは「手札から出す」で本人にだけ見えるメニューから選ぶ。
//! - 手番は 30 秒。時間切れはパス（場が空で自分が親のときは一番弱いカードを出す）。
//! - 結果は 大富豪・富豪・平民・貧民・大貧民。大富豪の勝利を core/game/hub/party_ranking.py に記録する（人間 2 人以上のときだけ）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:16:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:17:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:18:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:19:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:21:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:23:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:24:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:25:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:27:0)

const GAME_ID: &str = "daifugo";

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 30;

const TURN_SECONDS: i64 = 30;

const BOT_SECONDS: i64 = 1;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 6;

const JOKER: &str = "JOKER";

const PASS: &str = "パス";

const SUITS: &str = "SHDC";

const ORDER: (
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
    "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2",
);

// UNIMPLEMENTED: function make_deck: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:46:0)

fn rank(card: String) -> String {
    if card == JOKER {
        JOKER.to_string()
    } else {
        card[unimplemented!()]
    }
    .to_string()
}

fn strength(r: String, revolution: bool) -> i64 {
    "数字の強さ。ジョーカーは常に最強。";
    if r == JOKER {
        return 100;
    }
    let mut i = ORDER.index(r);
    if revolution {
        (ORDER.len() as i64) - 1 - i
    } else {
        i
    }
}

// UNIMPLEMENTED: function sort_hand: parameter `hand` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:62:0)

const SUIT_MARKS: &[(&str, &str)] = &[
    ("S", "スペード"),
    ("H", "ハート"),
    ("D", "ダイヤ"),
    ("C", "クラブ"),
];

fn card_label(card: String) -> String {
    "表示用にスート名で表す（内部表記 \"S5\" はそのまま保持）。\n\n    大富豪は「絵文字を使わない」が設計上の約束（テストで担保）なので、\n    スート記号（♠ 等）ではなく日本語のスート名で読みやすくする。\n    ";
    if card == JOKER {
        return "ジョーカー".to_string();
    }
    format!(
        "{}{}",
        SUIT_MARKS
            .iter()
            .find(|(k, _)| *k == card[0])
            .map(|(_, v)| *v)
            .unwrap_or(card[0]),
        card[unimplemented!()]
    )
}

// UNIMPLEMENTED: function label: parameter `play` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:80:0)

// UNIMPLEMENTED: function legal_plays: parameter `hand` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:84:0)

// UNIMPLEMENTED: function titles: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:104:0)

// UNIMPLEMENTED: class DaifugoGame: field `phase` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:115:0)

fn table_text(g: DaifugoGame) -> String {
    let mut table = if g.table {
        label(g.table)
    } else {
        "（なし）"
    };
    format!("場: {}", table)
        + if g.revolution {
            "　【革命中】"
        } else {
            ""
        }
}

// UNIMPLEMENTED: function card_spec_of: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:280:0)

// UNIMPLEMENTED: function cards_specs: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:285:0)

// UNIMPLEMENTED: function table_image: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:289:0)

// UNIMPLEMENTED: function hand_file: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:298:0)

// UNIMPLEMENTED: class PlaySelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:306:0)

// UNIMPLEMENTED: class PlayView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:316:0)

// UNIMPLEMENTED: class TurnPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:323:0)

// UNIMPLEMENTED: class Daifugo: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:354:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    let mut BOT_IDS = (-1, -2);
    let mut TurnView = TurnPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/daifugo/cog.py:636:0)
}
