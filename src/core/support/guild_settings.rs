//! サーバーごとの保存済み設定（以前は /setup で決めていたもの）。
//!
//! core/support/storage.py（Supabase の bot_kv、namespace "guild_settings"）に、サーバーごとに 1 件
//! ``{"<section>": {...}}`` の形で保存する。Supabase が使えないときはローカルの bot_kv.json に保存される。
//!
//! 読むときはメモリ上の写しから同期的に読む（``get``）。保存先からの読み直しは、最初に必要になったときと、
//! 前回の読み直しから ``RELOAD_INTERVAL`` 秒が過ぎたときに ``await ensure_loaded()`` で行う。
//! Web ダッシュボードから書き換えた設定も、この再読込で遅くとも間隔分だけ遅れて届く。
//! 保存（``update``）のときは間隔を待たず、そのギルドの最新を読み直してから変更を重ねる。
//! 古い写しを丸ごと書き戻して Web 側の保存を巻き戻さないため。
//!
//!     store = get_store()
//!     await store.ensure_loaded()
//!     store.get(guild_id, "auth")                 # -> {"role_id": ..., ...}
//!     await store.update(guild_id, "auth", role_id=123)

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:17:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:19:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:20:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:21:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:22:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:23:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:25:0)

const NAMESPACE: &str = "guild_settings";

const RELOAD_INTERVAL: f64 = 60.0;

// UNIMPLEMENTED: class GuildSettings: field `kv` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:35:0)

fn get_store() -> GuildSettings {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:147:4)
    if _store == () {
        let mut _store = GuildSettings::new();
    }
    _store
}

fn set_store(store: Option<GuildSettings>) {
    "テスト用: 保存先を差し替える（None で既定に戻す）。";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:155:4)
    let mut _store = store;
}

const AUTOPLAY_SECTION: &str = "autoplay";

const AUTOPLAY_DEFAULTS: &[(&str, bool)] = &[("enabled", true)];

fn autoplay_enabled(guild_id: Option<i64>) -> bool {
    "このサーバーで放置したプレイヤーの番を代わりに進めるか（既定はオン）。\n\n    切り替え: ``await get_store().update(guild_id, AUTOPLAY_SECTION, enabled=False)``\n    ";
    if guild_id == () {
        return AUTOPLAY_DEFAULTS
            .iter()
            .find(|(k, _)| *k == "enabled")
            .map(|(_, v)| *v)
            .unwrap();
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:171:4)
    let mut raw = get_store().get(guild_id, AUTOPLAY_SECTION);
    let mut value = raw.get("enabled");
    if isinstance(value, bool) {
        value
    } else {
        AUTOPLAY_DEFAULTS
            .iter()
            .find(|(k, _)| *k == "enabled")
            .map(|(_, v)| *v)
            .unwrap()
    }
}

const WEATHER_SECTION: &str = "weather";

fn __data_WEATHER_DEFAULTS() -> &'static HashMap<String, Any> {
    static DATA: std::sync::OnceLock<HashMap<String, Any>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("default_area", ()),
            ("post_enabled", false),
            ("post_channel_id", ()),
            ("post_time", ()),
            ("posted_date", ()),
        ])
    })
}

fn weather_settings(guild_id: i64) -> HashMap<String, Any> {
    "このサーバーの天気設定を、既定値で補って返す。";
    let mut raw = get_store().get(guild_id, WEATHER_SECTION);
    let mut result = dict(__data_WEATHER_DEFAULTS());
    if isinstance(raw.get("default_area"), str) && raw["default_area"] {
        result["default_area"] = raw["default_area"];
    }
    if isinstance(raw.get("post_enabled"), bool) {
        result["post_enabled"] = raw["post_enabled"];
    }
    if isinstance(raw.get("post_channel_id"), int) {
        result["post_channel_id"] = raw["post_channel_id"];
    }
    if isinstance(raw.get("post_time"), str) && raw["post_time"] {
        result["post_time"] = raw["post_time"];
    }
    if isinstance(raw.get("posted_date"), str) && raw["posted_date"] {
        result["posted_date"] = raw["posted_date"];
    }
    result
}

// UNIMPLEMENTED: function weather_post_due: parameter `now` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/guild_settings.py:207:0)

const NEWS_SECTION: &str = "news";

fn __data_NEWS_DEFAULTS() -> &'static HashMap<String, Any> {
    static DATA: std::sync::OnceLock<HashMap<String, Any>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("enabled", false),
            ("channel_id", ()),
            ("feeds", vec!["top"]),
            ("seen", vec![]),
            ("custom_feeds", vec![]),
            ("custom_seen", vec![]),
            ("custom_seeded", vec![]),
        ])
    })
}

const NEWS_SEEN_LIMIT: i64 = 60;

const MAX_CUSTOM_FEEDS: i64 = 3;

fn news_settings(guild_id: i64) -> HashMap<String, Any> {
    "このサーバーのニュース通知設定を、既定値で補って返す。";
    let mut raw = get_store().get(guild_id, NEWS_SECTION);
    let mut result = dict(__data_NEWS_DEFAULTS());
    result["feeds"] = list(__data_NEWS_DEFAULTS()["feeds"]);
    result["seen"] = vec![];
    result["custom_feeds"] = vec![];
    result["custom_seen"] = vec![];
    result["custom_seeded"] = vec![];
    if isinstance(raw.get("enabled"), bool) {
        result["enabled"] = raw["enabled"];
    }
    if isinstance(raw.get("channel_id"), int) {
        result["channel_id"] = raw["channel_id"];
    }
    let mut feeds = raw.get("feeds");
    if isinstance(feeds, list) {
        let mut cleaned = feeds
            .iter()
            .filter(|key| isinstance(**key, str) && **key)
            .map(|key| *key)
            .collect();
        if cleaned {
            result["feeds"] = cleaned;
        }
    }
    let mut seen = raw.get("seen");
    if isinstance(seen, list) {
        result["seen"] = seen
            .iter()
            .filter(|link| isinstance(**link, str) && **link)
            .map(|link| *link)
            .collect()[unimplemented!()];
    }
    let mut raw_feeds = raw.get("custom_feeds");
    if isinstance(raw_feeds, list) {
        let mut cleaned_feeds = vec![];
        for entry in raw_feeds {
            if !isinstance(entry, dict) {
                continue;
            }
            let mut name = entry.get("name");
            let mut url = entry.get("url");
            if isinstance(name, str)
                && name.strip()
                && isinstance(url, str)
                && url.startswith(("https://", "http://"))
            {
                cleaned_feeds.push(HashMap::from([
                    ("name", name.strip()[unimplemented!()]),
                    ("url", url.strip()[unimplemented!()]),
                ]));
            }
            if (cleaned_feeds.len() as i64) >= MAX_CUSTOM_FEEDS {
                break;
            }
        }
        result["custom_feeds"] = cleaned_feeds;
    }
    let mut custom_seen = raw.get("custom_seen");
    if isinstance(custom_seen, list) {
        result["custom_seen"] = custom_seen
            .iter()
            .filter(|link| isinstance(**link, str) && **link)
            .map(|link| *link)
            .collect()[unimplemented!()];
    }
    let mut custom_seeded = raw.get("custom_seeded");
    if isinstance(custom_seeded, list) {
        result["custom_seeded"] = custom_seeded
            .iter()
            .filter(|u| isinstance(**u, str) && **u)
            .map(|u| *u)
            .collect()[unimplemented!()];
    }
    result
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _store: Option<GuildSettings> = None;
}
