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

use std::path::PathBuf;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/gacha/gacha.py:24:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.gacha.gacha"))
}

pub const SINGLE_PRICE: i64 = 500;

pub const TEN_PRICE: i64 = 4500;

pub const TEN_COUNT: i64 = 10;

pub const PARTY_MAX: i64 = 3;

pub const DUPLICATE_COINS: &[(&str, i64)] = &[("N", 50), ("R", 150), ("SR", 500), ("SSR", 2000)];

pub const RARITY_WEIGHTS: &[(&str, i64)] = &[("N", 50), ("R", 35), ("SR", 12), ("SSR", 3)];

pub const RARITY_ORDER: (&str, &str, &str, &str) = ("N", "R", "SR", "SSR");

pub const RARITY_POINTS: &[(&str, i64)] = &[("N", 1), ("R", 2), ("SR", 3), ("SSR", 4)];

pub const PARTY_BONUS_RATE_PER_POINT: f64 = 0.02;

pub const PITY_LIMIT: i64 = 90;

pub const HISTORY_REASON: &str = "gacha";

pub const HISTORY_REASON_DUP: &str = "gacha_dup";

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const _CAST: &[(&str, &str, &str, &str, &str)] = &[("villager", "一般通過あごむに", "村人陣営", "空気。", "N"), ("tough-muni", "タフむに", "村人陣営", "殺された時に最後の一撃で相手を道連れにする根性の一般通過。", "N"), ("nyurou", "入狼", "村人陣営", "人狼のような名前の村人。占われると黒判定が出る不幸なやつ。", "N"), ("baker", "パン屋", "村人陣営", "生きていれば朝にパンを配る。飯を食え。", "N"), ("marble-breaker", "ビー玉ブレイカー", "村人陣営", "占い師の判定が30%の確率でひっくり返る。", "N"), ("netizen", "ネット民", "村人陣営", "一般の役職と違い夜に発言でき昼に発言できない。", "N"), ("aho", "アホ", "村人陣営", "役職効果はなく村人陣営。占うと白判定となる。表示上はメンヘラ、ハゲ、狂人のいずれかに偽装されている。", "N"), ("slave", "奴隷", "村人陣営", "貴族とセットで発生。貴族が死ぬと代わりに死ぬ。貴族が誰か分かる。", "N"), ("seer", "占い師", "村人陣営", "毎晩1人を占える。安物のビー玉を使って白か黒かを見抜く。", "R"), ("medium", "霊媒師", "村人陣営", "昨日追放された者が白か黒か分かる。占い師とは商売敵なので中が悪い。", "R"), ("knight", "騎士", "村人陣営", "毎晩1人をつまようじで守る。自分は守れない不器用なやつ。", "R"), ("maasai", "マサイ族", "村人陣営", "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。", "R"), ("madman", "狂人", "人狼陣営", "人狼の味方をする人間。人狼が誰かは知らないが、とにかく場を乱す。", "R"), ("hage", "ハゲ", "第三者陣営", "追放されたら勝利。髪の毛が観測できないバグのせいで目立ちすぎる。", "R"), ("noble", "貴族", "村人陣営", "奴隷とセットで発生。死亡判定を自動的に奴隷に肩代わりさせることができる（奴隷が存在する場合）。奴隷が誰か分かる。", "R"), ("lovers", "リア充", "村人陣営", "2人1組で存在し、お互いが誰かを知っている。片方が死ぬともう片方も道連れになる。実は片方が不倫しているが見た目が同じにしか見えないのでどちらかかは分からない", "R"), ("chairman", "議長", "村人陣営", "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。", "R"), ("party-person", "陽キャ", "村人陣営", "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら陽キャが死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は酔い潰してそのプレイヤーの夜のアクションをキャンセルする。", "R"), ("great-medium", "大霊媒師", "村人陣営", "霊媒師の上位職。追放者の白黒を自動通知に加え、夜に死者ならば誰でも調べられ役職まで判明する。", "SR"), ("trapper", "罠師", "村人陣営", "騎士の上位職。対象を守るだけでなく、狼が守った対象を襲撃した場合にその狼を返り討ちにする。", "SR"), ("big-wolf", "デカ狼", "人狼陣営", "占い師を賄賂で黙らせる人狼。占い師に白判定を出させる。霊媒師には黒と出る。", "SR"), ("fanatic", "狂信者", "人狼陣営", "人狼とデカ狼が誰かを知っている熱狂的なファン。人狼陣営の参謀。", "SR"), ("musician", "ミュージシャン", "村人陣営", "陽キャの発展職。ゲーム中1度だけ夜にパーティを開催してランダムに4人を招待できる。招待者は殺されなくなり夜のアクションもキャンセル。ただし人狼/デカ狼が混じっていた場合30%で招待者の中の非狼陣営が1人死亡。", "SR"), ("wankoro", "ワンころ", "第三者陣営", "最初に飼い主を決める。飼い主が死ぬかいない場合は野良化して人狼になる。占うと黒判定が出る。", "SR"), ("bat-muni", "コウモリむに", "第三者陣営", "ハゲの上位職。ただし最後まで生き残れば追加勝利できる。", "SR"), ("mokumoku", "もくもく", "第三者陣営", "ビー玉ブレイカーの発展職。3フェーズ全員の役職構成が非公開になる。死ぬと即時に役職構成が公開される。夜の行動ログももくもくになる", "SR"), ("werewolf", "人狼", "人狼陣営", "村人を食べる。仲間同士は誰が人狼か知っている。", "SSR"), ("menhera", "メンヘラ", "第三者陣営", "自分に関与した（占う、守る、食べる）者を物理的に消去する。占うと黒判定が出る。", "SSR"), ("yandere", "ヤンデレ", "人狼陣営", "メンヘラの発展職、人狼1人をランダムに選びその人狼に夜干渉した人間を殺す。", "SSR"), ("agomuni-cannon", "あごむに破道砲", "第三者陣営", "自爆して対象を道連れにする。さらにもう1人も誤発で巻き込む。（※3日目の夜以降に使用可能）", "SSR")];

// UNIMPLEMENTED: function `_roll_one` has unannotated parameter(s): rng (core/game/gacha/gacha.py:152:0)

// UNIMPLEMENTED: function `roll_characters` has unannotated parameter(s): rng (core/game/gacha/gacha.py:159:0)

// UNIMPLEMENTED: function `roll_pulls` has unannotated parameter(s): rng (core/game/gacha/gacha.py:169:0)

pub fn party_power_of(party_ids: Vec<String>) -> i64 {
    let mut total = 0;
    for char_id in party_ids {
        let mut character = CHARACTER_BY_ID.get(format!("{}", char_id));
        if character.is_some() {
            total += RARITY_POINTS
                .iter()
                .find(|(__k, _)| *__k == character["rarity"])
                .map(|(_, __v)| *__v)
                .unwrap_or(0);
        }
    }
    total
}

// UNIMPLEMENTED: function `character_line` has unannotated parameter(s): character (core/game/gacha/gacha.py:208:0)

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/game/gacha/gacha.py:218:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/game/gacha/gacha.py:222:0)

pub fn __data__DEFAULT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("gacha.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GACHA_DATA_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class GachaStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/gacha/gacha.py:260:0)

pub fn main() {
    let mut _EMOJI_BY_ID = serde_json::json!({ "villager": crate::core::support::emojis::AGOMUNI, "seer": crate::core::support::emojis::URANAI, "medium": crate::core::support::emojis::REIBAI, "great-medium": crate::core::support::emojis::REIBAI, "knight": crate::core::support::emojis::KISHI, "nyurou": crate::core::support::emojis::NYUROU, "baker": crate::core::support::emojis::PANYA, "maasai": crate::core::support::emojis::MASAI, "werewolf": crate::core::support::emojis::JINROU, "big-wolf": crate::core::support::emojis::JINROU, "madman": crate::core::support::emojis::KYOJIN, "fanatic": crate::core::support::emojis::KYOJIN, "hage": crate::core::support::emojis::HAGE, "menhera": crate::core::support::emojis::MENHERA, "yandere": crate::core::support::emojis::MENHERA, "agomuni-cannon": crate::core::support::emojis::AGOMUNIMUNI });
    // UNIMPLEMENTED: annotated assignment `CHARACTERS` has an unsupported type annotation (core/game/gacha/gacha.py:134:0)
    let mut CHARACTER_BY_ID = CHARACTERS
        .into_iter()
        .map(|c| (c["id"], c))
        .collect::<std::collections::HashMap<_, _>>();
    // UNIMPLEMENTED: annotated assignment `_BY_RARITY` has an unsupported type annotation (core/game/gacha/gacha.py:146:0)
}
