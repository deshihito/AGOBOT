//! 「星か爆弾か」（Skull 系ブラフ＆競りゲーム）の純ロジック。
//!
//! - 各自ディスク4枚（星3・爆弾1）を持つ。ラウンドでは順番に自分の前に
//!   1枚ずつ伏せて置いていく。置く代わりに「挑戦」を宣言すると競りが始まる。
//! - 競り: 宣言数（場の全ディスクからめくれる枚数）を +1 で競り上げ、パスで脱落。
//!   最高宣言者はまず自分の山から、次に他人の山を選んで上からめくる。
//! - 爆弾をめくったら失敗: 自分のディスクをランダムに1枚失う（全て失うと脱落）。
//!   宣言数ぶん全て星なら成功: マットを1枚返し、2回成功で勝利。
//! - v1簡略化: 失敗時の喪失ディスクは「相手が選ぶ」ではなくランダム（原典準拠の
//!   選択式はUI往復が増えるため。判断は実装ログに明記）。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/hoshi.py:13:0)

const FLOWER: &str = "star";

const BOMB: &str = "bomb";

const START_DISCS: i64 = 4;

// UNIMPLEMENTED: class HoshiGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/hoshi.py:20:0)

fn main() {}
