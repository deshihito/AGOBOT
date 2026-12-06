//! 連携広告枠の共通部品。
//!
//! 連携クリエイティブ（パートナー／自社の告知）を1か所で管理し、
//! 表示面（いまは boardNotify RTA の記録表示）が順送りで1件ずつ出す。
//!
//! クリエイティブの供給元は2つ：
//! - ハウス枠：このファイルの定数 ``CREATIVES``（自社告知）。
//! - パートナー広告：Web の広告申請システムで承認された申請。
//!   bot_kv の ``partner_ads`` 名前空間（1申請＝1キー）に Web 側だけが書き、
//!   Bot は読むだけ。承認された広告は掲載期限なしで永続表示される
//!   （2026-11-10 のユーザー決定で、承認から30日の期限は撤廃）。
//!   Bot は読み取り時点の判定（承認済み・対象ギルドが guild_registry に
//!   現存）で配信対象を決めるため、Bot 退出による自動失効も、レコードを
//!   書き換えずに読み取りで効く。レコードの ``expires_at`` は旧仕様の
//!   名残で、Bot は無視する（互換のため残っていても構わない）。
//!
//! 配信の配分は、承認広告がある間はハウス枠を合算25%相当に間引き
//! （4回に1回）、残りを承認広告が均等に回す。承認広告が0件なら
//! ハウス枠だけの順送り（従来どおり）。
//!
//! 読み取りは60秒TTLのメモリキャッシュ。``pick_creative()`` は同期関数の
//! ため、キャッシュが古いときは裏で非同期に読み直しを予約する。
//! 読み込みに失敗したら手元のキャッシュ（初回は空＝ハウス枠のみ）で
//! 配信を続ける。広告の読み取り失敗で記録表示そのものが送れなくなる
//! ことは決してない。
//!
//! 広告枠は強制表示：ギルドごとの ON/OFF は無い。旧仕様で使っていた
//! guild_settings の "boardnotify" セクション（キー ads_enabled）は
//! もう読み書きしない（保存済みの値が残っていても無視される）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/ads.py:31:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/ads.py:33:0)

// UNIMPLEMENTED: import itertools (/home/hatch/workspace/BOT-xlate-src/core/ads.py:34:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/ads.py:35:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/ads.py:36:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/ads.py:37:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/ads.py:38:0)

const FIELD_NAME: &str = "連携";

const PARTNER_NAMESPACE: &str = "partner_ads";

const REGISTRY_NAMESPACE: &str = "guild_registry";

const CACHE_TTL_SECONDS: f64 = 60.0;

const HOUSE_SLOT_INTERVAL: i64 = 4;

struct Creative {}

impl Creative {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/ads.py:56:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/ads.py:57:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/ads.py:58:4)
}

fn __data__partner_creatives() -> &'static Vec<Creative> {
    static DATA: std::sync::OnceLock<Vec<Creative>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![])
}

fn __data__partner_loaded_at() -> &'static Option<f64> {
    static DATA: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| None)
}

fn _get_kv(namespace: String) -> Any {
    if _kv_factory != () {
        return _kv_factory(namespace);
    }
    // UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/ads.py:93:4)
    KVStore(namespace)
}

// UNIMPLEMENTED: function set_kv_factory: parameter `factory` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/ads.py:98:0)

// UNIMPLEMENTED: function partner_creatives_from_records: parameter `records` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/ads.py:104:0)

fn _schedule_refresh() {
    "キャッシュが古ければ、裏で読み直しを予約する（同期呼び出し用）。";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/ads.py:174:4)
    if __data__partner_loaded_at() != ()
        && time::monotonic() - __data__partner_loaded_at() < CACHE_TTL_SECONDS
    {
        return;
    }
    if _partner_refresh_task != () && !_partner_refresh_task.done() {
        return;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/ads.py:182:4)
    let mut r#loop = asyncio::get_running_loop();
    let mut _partner_refresh_task = r#loop.create_task(refresh_partner_ads());
}

fn _pick_house() -> Option<Creative> {
    if !CREATIVES {
        return None;
    }
    Some(CREATIVES[(next(_house_counter) % (CREATIVES.len() as i64)) as usize])
}

fn pick_creative() -> Option<Creative> {
    "次のクリエイティブを返す。\n\n    承認広告がある間は4回に1回だけハウス枠を出し、残りは承認広告を\n    均等に回す。承認広告が無い／全体が空なら従来どおりハウス枠の\n    順送り（空なら None で、呼び出し側は枠自体を出さない）。\n    選択は呼び出し時点（＝投稿時点）で固定され、再描画では変わらない。\n    ";
    _schedule_refresh();
    let mut partners = __data__partner_creatives();
    if !partners.is_empty() {
        let mut slot = next(_slot_counter);
        if slot % HOUSE_SLOT_INTERVAL != 0 {
            return Some(partners[(next(_partner_counter) % (partners.len() as i64)) as usize]);
        }
    }
    _pick_house()
}

fn ad_field(creative: Option<Creative>) -> Option<(String, String)> {
    "embed 用の (フィールド名, 値) を返す。値側はクリッカブルなリンク。";
    if creative == () {
        return None;
    }
    Some((
        FIELD_NAME.to_string(),
        format!("[{}]({})", creative.text, creative.url),
    ))
}

fn next_ad_field() -> Option<(String, String)> {
    "次に表示する広告枠フィールド（無ければ None）。";
    ad_field(pick_creative())
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut CREATIVES: Vec<Creative> = vec![Creative::new(), Creative::new()];
    let mut _slot_counter = itertools::count();
    let mut _house_counter = itertools::count();
    let mut _partner_counter = itertools::count();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/ads.py:83:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/ads.py:86:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/ads.py:141:0)
}
