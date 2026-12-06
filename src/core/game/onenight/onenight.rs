//! ワンナイト人狼のロジック（Discord 非依存）。
//!
//! 3〜6人・夜は1回だけの短縮版人狼。プレイヤー人数＋2枚のカードを使い、
//! 余った2枚は中央に置かれる。役職は 狼×2・占い・怪盗・村人（残り）。
//!
//! 夜の行動（解決順は 占い → 怪盗。占いは交換前の役職を見る）:
//! - 狼: 仲間の狼が分かる（1人だけなら中央のカード1枚を見られる）
//! - 占い: プレイヤー1人の役職を見るか、中央の2枚を見る
//! - 怪盗: プレイヤー1人と自分のカードを交換し、交換後の自分の役職を確認する
//!
//! 勝敗は「最終的なカード」で判定する。処刑は最多票（同票は全員処刑）。
//! プレイヤーの中に狼が1人もいない場合は「平和な夜」として村人陣営の勝ち。

use std::collections::HashMap;

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/onenight.py:15:0)

const WOLF: &str = "人狼";

const SEER: &str = "占い師";

const ROBBER: &str = "怪盗";

const VILLAGER: &str = "村人";

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 6;

// UNIMPLEMENTED: function build_deck: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/onenight.py:33:0)

// UNIMPLEMENTED: class OneNightSession: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/onenight.py:41:0)

fn main() {
    let mut ROLE_INFO = HashMap::from([
        (
            WOLF,
            "人狼陣営。仲間の人狼が分かります。正体がばれずに誰か村人側が処刑されれば勝ちです。",
        ),
        (
            SEER,
            "村人陣営。プレイヤー1人の役職か、中央のカード2枚を見られます。",
        ),
        (
            ROBBER,
            "村人陣営。プレイヤー1人と自分のカードを交換します。勝敗は交換後の役職で決まります。",
        ),
        (
            VILLAGER,
            "村人陣営。特別な能力はありません。話し合いで人狼を見つけましょう。",
        ),
    ]);
}
