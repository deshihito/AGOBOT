//! 編成ガチャ＋キャラ収集の単一の置き場。
//!
//! 原典（パンBot）の編成ガチャは characters.json 前提で、そのファイルは
//! 未共有かつ中身は他社IPのため使えない。ユーザー指示（2026-11-06）に
//! より、キャストは AGO BOT の人狼（core/game/jinrou/common.py の HELP_ROLES）
//! に出てくるアゴキャラ／役職をそのまま使う。全30役職を収録し、
//! レアリティは役職の格・希少さに寄せて付けた（上位職・発展職・陣営の
//! 要は高レア）。名前・陣営・説明は HELP_ROLES と一致させる（テストで
//! 突き合わせる）。
//!
//! 仕組み（AGO 側の設計）:
//! - レアリティ4段階（N/R/SR/SSR）。抽選は段階の重み → 段階内一様
//! - 10連は R 以上が1体確定
//! - かぶりはレアリティ別のコインへ自動変換する
//! - 編成は所持キャラから最大3体（お気に入り表示用）
//!
//! 保存は data/gacha.json（環境変数 GACHA_DATA_PATH で変更可）に
//! メモリ主体＋バッチフラッシュ＋原子差し替え。コインの支払いと
//! 変換の付与は cogs/gacha.py が wallet の CAS 経路で行う。

use std::collections::HashMap;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:22:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:24:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:26:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:28:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:29:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:30:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:32:0)

// UNIMPLEMENTED: import core.store_flush (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:34:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:35:0)

const SINGLE_PRICE: i64 = 500;

const TEN_PRICE: i64 = 4500;

const TEN_COUNT: i64 = 10;

const PARTY_MAX: i64 = 3;

const DUPLICATE_COINS: &[(&str, i64)] = &[("N", 50), ("R", 150), ("SR", 500), ("SSR", 2000)];

const RARITY_WEIGHTS: &[(&str, i64)] = &[("N", 50), ("R", 35), ("SR", 12), ("SSR", 3)];

const RARITY_ORDER: (&str, &str, &str, &str) = ("N", "R", "SR", "SSR");

const RARITY_POINTS: &[(&str, i64)] = &[("N", 1), ("R", 2), ("SR", 3), ("SSR", 4)];

const PARTY_BONUS_RATE_PER_POINT: f64 = 0.02;

const PITY_LIMIT: i64 = 90;

const HISTORY_REASON: &str = "gacha";

const HISTORY_REASON_DUP: &str = "gacha_dup";

const FLUSH_EVERY_EVENTS: i64 = 20;

const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

const _CAST: &[(&str, &str, &str, &str, &str)] = &[("villager", "一般通過あごむに", "村人陣営", "空気。", "N"), ("tough-muni", "タフむに", "村人陣営", "殺された時に最後の一撃で相手を道連れにする根性の一般通過。", "N"), ("nyurou", "入狼", "村人陣営", "人狼のような名前の村人。占われると黒判定が出る不幸なやつ。", "N"), ("baker", "パン屋", "村人陣営", "生きていれば朝にパンを配る。飯を食え。", "N"), ("marble-breaker", "ビー玉ブレイカー", "村人陣営", "占い師の判定が30%の確率でひっくり返る。", "N"), ("netizen", "ネット民", "村人陣営", "一般の役職と違い夜に発言でき昼に発言できない。", "N"), ("aho", "アホ", "村人陣営", "役職効果はなく村人陣営。占うと白判定となる。表示上はメンヘラ、ハゲ、狂人のいずれかに偽装されている。", "N"), ("slave", "奴隷", "村人陣営", "貴族とセットで発生。貴族が死ぬと代わりに死ぬ。貴族が誰か分かる。", "N"), ("seer", "占い師", "村人陣営", "毎晩1人を占える。安物のビー玉を使って白か黒かを見抜く。", "R"), ("medium", "霊媒師", "村人陣営", "昨日追放された者が白か黒か分かる。占い師とは商売敵なので中が悪い。", "R"), ("knight", "騎士", "村人陣営", "毎晩1人をつまようじで守る。自分は守れない不器用なやつ。", "R"), ("maasai", "マサイ族", "村人陣営", "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。", "R"), ("madman", "狂人", "人狼陣営", "人狼の味方をする人間。人狼が誰かは知らないが、とにかく場を乱す。", "R"), ("hage", "ハゲ", "第三者陣営", "追放されたら勝利。髪の毛が観測できないバグのせいで目立ちすぎる。", "R"), ("noble", "貴族", "村人陣営", "奴隷とセットで発生。死亡判定を自動的に奴隷に肩代わりさせることができる（奴隷が存在する場合）。奴隷が誰か分かる。", "R"), ("lovers", "リア充", "村人陣営", "2人1組で存在し、お互いが誰かを知っている。片方が死ぬともう片方も道連れになる。実は片方が不倫しているが見た目が同じにしか見えないのでどちらかかは分からない", "R"), ("chairman", "議長", "村人陣営", "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。", "R"), ("party-person", "陽キャ", "村人陣営", "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら陽キャが死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は酔い潰してそのプレイヤーの夜のアクションをキャンセルする。", "R"), ("great-medium", "大霊媒師", "村人陣営", "霊媒師の上位職。追放者の白黒を自動通知に加え、夜に死者ならば誰でも調べられ役職まで判明する。", "SR"), ("trapper", "罠師", "村人陣営", "騎士の上位職。対象を守るだけでなく、狼が守った対象を襲撃した場合にその狼を返り討ちにする。", "SR"), ("big-wolf", "デカ狼", "人狼陣営", "占い師を賄賂で黙らせる人狼。占い師に白判定を出させる。霊媒師には黒と出る。", "SR"), ("fanatic", "狂信者", "人狼陣営", "人狼とデカ狼が誰かを知っている熱狂的なファン。人狼陣営の参謀。", "SR"), ("musician", "ミュージシャン", "村人陣営", "陽キャの発展職。ゲーム中1度だけ夜にパーティを開催してランダムに4人を招待できる。招待者は殺されなくなり夜のアクションもキャンセル。ただし人狼/デカ狼が混じっていた場合30%で招待者の中の非狼陣営が1人死亡。", "SR"), ("wankoro", "ワンころ", "第三者陣営", "最初に飼い主を決める。飼い主が死ぬかいない場合は野良化して人狼になる。占うと黒判定が出る。", "SR"), ("bat-muni", "コウモリむに", "第三者陣営", "ハゲの上位職。ただし最後まで生き残れば追加勝利できる。", "SR"), ("mokumoku", "もくもく", "第三者陣営", "ビー玉ブレイカーの発展職。3フェーズ全員の役職構成が非公開になる。死ぬと即時に役職構成が公開される。夜の行動ログももくもくになる", "SR"), ("werewolf", "人狼", "人狼陣営", "村人を食べる。仲間同士は誰が人狼か知っている。", "SSR"), ("menhera", "メンヘラ", "第三者陣営", "自分に関与した（占う、守る、食べる）者を物理的に消去する。占うと黒判定が出る。", "SSR"), ("yandere", "ヤンデレ", "人狼陣営", "メンヘラの発展職、人狼1人をランダムに選びその人狼に夜干渉した人間を殺す。", "SSR"), ("agomuni-cannon", "あごむに破道砲", "第三者陣営", "自爆して対象を道連れにする。さらにもう1人も誤発で巻き込む。（※3日目の夜以降に使用可能）", "SSR")];

// UNIMPLEMENTED: function _roll_one: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:152:0)

// UNIMPLEMENTED: function roll_characters: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:159:0)

// UNIMPLEMENTED: function roll_pulls: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:169:0)

fn party_power_of(party_ids: Vec<String>) -> i64 {
    "編成中キャラのレアリティ点合計（編成ボーナス S3 の P）。";
    let mut total = 0;
    for char_id in party_ids {
        let mut character = CHARACTER_BY_ID.get((char_id.to_string()));
        if character != () {
            total += RARITY_POINTS
                .iter()
                .find(|(k, _)| *k == character["rarity"])
                .map(|(_, v)| *v)
                .unwrap_or(0);
        }
    }
    total
}

fn character_line(character: HashMap<String, Any>) -> String {
    "結果・コレクション表示用の1行。";
    let mut emoji = if character.get(&"emoji").cloned() {
        format!("{} ", character["emoji"])
    } else {
        ""
    };
    format!(
        "{}**{}**（{}／{}）",
        emoji, character["name"], character["rarity"], character["faction"]
    )
}

fn _empty_state() -> HashMap<String, Any> {
    HashMap::from([("users", HashMap::new())])
}

fn _clean_state(raw: Any) -> HashMap<String, Any> {
    let mut state = _empty_state();
    if !isinstance(raw, dict) {
        return state;
    }
    let mut users = raw.get("users");
    if isinstance(users, dict) {
        for (uid, entry) in users.items() {
            if !isinstance(entry, dict) {
                continue;
            }
            let mut owned_raw = entry.get("owned");
            let mut owned = HashMap::new();
            if isinstance(owned_raw, dict) {
                for (char_id, count) in owned_raw.items() {
                    if CHARACTER_BY_ID.contains(&char_id) && isinstance(count, int) && count > 0 {
                        owned[(char_id.to_string())] = count;
                    }
                }
            }
            let mut party_raw = entry.get("party");
            let mut party = if isinstance(party_raw, list) {
                party_raw
                    .iter()
                    .filter(|char_id| {
                        isinstance(party_raw, list) && __truthy(&owned[(**char_id.to_string())])
                    })
                    .map(|char_id| (*char_id.to_string()))
                    .collect()[unimplemented!()]
            } else {
                vec![]
            };
            let mut pulls = entry.get("total_pulls");
            let mut pity = entry.get("pity");
            state["users"][(uid.to_string()) as usize] = HashMap::from([
                ("owned", owned),
                ("party", party),
                (
                    "total_pulls",
                    if isinstance(pulls, int) && pulls > 0 {
                        (pulls as i64)
                    } else {
                        0
                    },
                ),
                (
                    "pity",
                    if isinstance(pity, int) && pity > 0 {
                        (pity as i64)
                    } else {
                        0
                    },
                ),
            ]);
        }
    }
    state
}

fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("GACHA_DATA_PATH") || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class GachaStore: inheritance from DirtyFlushMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:260:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _EMOJI_BY_ID = HashMap::from([
        ("villager", emojis.AGOMUNI),
        ("seer", emojis.URANAI),
        ("medium", emojis.REIBAI),
        ("great-medium", emojis.REIBAI),
        ("knight", emojis.KISHI),
        ("nyurou", emojis.NYUROU),
        ("baker", emojis.PANYA),
        ("maasai", emojis.MASAI),
        ("werewolf", emojis.JINROU),
        ("big-wolf", emojis.JINROU),
        ("madman", emojis.KYOJIN),
        ("fanatic", emojis.KYOJIN),
        ("hage", emojis.HAGE),
        ("menhera", emojis.MENHERA),
        ("yandere", emojis.MENHERA),
        ("agomuni-cannon", emojis.AGOMUNIMUNI),
    ]);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/game/gacha/gacha.py:134:0)
    let mut CHARACTER_BY_ID = unimplemented!();
    let mut _BY_RARITY: HashMap<String, Vec<HashMap<String, Any>>> = unimplemented!();
    let mut _DEFAULT_PATH = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf()
        .join("data")
        .join("gacha.json");
}
