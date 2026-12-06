//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）の純ロジック。
//!
//! ルール（AGO版 v1・適応は実装ログ参照）:
//! - 各自ダイス5個を伏せて振る（自分の出目だけ ephemeral で確認）。
//! - 手番の人は「場全体で（値）の目が（個数）個ある」と宣言する。
//!   次の人は宣言を上げるか、「嘘だ！」で全ダイスを公開して判定する。
//! - 1の目はワイルド（宣言した値として数える。1そのものの宣言では1だけ数える）。
//! - 宣言が本当なら指摘者が、嘘なら宣言者がダイスを1個失う。失った人が次の親。
//! - ダイスを全て失うと脱落。最後に残った1人の勝ち。
//!
//! 伝統ゲーム（パブリックドメイン）なのでルール自体の権利問題はない。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/liardice.py:14:0)

const DICE_START: i64 = 5;

fn count_matching(all_dice: Vec<i64>, face: i64) -> i64 {
    "場の全ダイスのうち、宣言 face に該当する数（1は face!=1 のときワイルド）。";
    if face == 1 {
        return all_dice.iter().filter(|d| **d == 1).count() as i64;
    }
    all_dice.iter().filter(|d| **d == face || **d == 1).count() as i64
}

fn is_legal_raise(prev: Option<(i64, i64)>, new: (i64, i64)) -> bool {
    "宣言 (個数, 値) が prev より強い正当な上げかどうか。\n\n    - 初回宣言（prev=None）は値2〜6・個数1以上。\n    - 値1以外同士: 個数を増やす、または個数同じで値を上げる。\n    - 値1へ移る: 個数は ceil(前個数/2) 以上。\n    - 値1から戻る: 個数は 前個数×2+1 以上で値2〜6。\n    ";
    (count, face) = new;
    if count < 1 || face < 1 || face > 6 {
        return false;
    }
    if prev == () {
        return face != 1;
    }
    (pcount, pface) = prev;
    if pface == 1 {
        if face == 1 {
            return count > pcount;
        }
        return count >= pcount * 2 + 1;
    }
    if face == 1 {
        return count >= pcount + 1 / 2;
    }
    count > pcount || count == pcount && face > pface
}

// UNIMPLEMENTED: class LiarDiceGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/liardice.py:49:0)

fn main() {}
