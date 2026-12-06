//! Discord Quest 通知の取得・UI。元 cogs/support.py から分割。

use std::collections::HashMap;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:3:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:5:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:6:0)

// UNIMPLEMENTED: import sns (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:7:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:8:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:9:0)

const QUEST_SECTION: &str = "quest_notify";

const QUEST_MAX_SEEN: i64 = 2000;

const QUEST_MAX_SEND_PER_CYCLE: i64 = 5;

const QUEST_POLL_SECONDS: i64 = 900;

const QUEST_USER_AGENT: &str = "SupportBot-QuestNotifier/1.0";

const QUEST_FEED_URL: &str = "https://api.discordquest.com/api/quests";

const QUEST_REGIONS_URL: &str = "https://api.discordquest.com/api/regions";

const QUEST_LANG_SECTIONS: (&str, &str, &str, &str) =
    ("language", "localization", "locale", "lang");

const QUEST_LANG_KEYS: (&str, &str, &str, &str, &str) =
    ("language", "locale", "lang", "code", "value");

// UNIMPLEMENTED: function quest_language_countries: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:46:0)

struct QuestRegion {}

impl QuestRegion {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:56:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:57:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:58:4)

    // UNIMPLEMENTED: function available_in: parameter `countries` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:60:4)
}

// UNIMPLEMENTED: function _quest_country: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:70:0)

fn parse_quest_regions(data: Vec<u8>) -> HashMap<String, QuestRegion> {
    "/api/regions を {quest_id: QuestRegion} にする。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:79:4)
    let mut payload =
        serde_json::from_str::<serde_json::Value>(&data.removeprefix(unimplemented!())).unwrap();
    let mut rows = if payload.is_object() {
        __get(&payload, "quests")
    } else {
        payload
    };
    if !rows.is_array() {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:85:8)
        panic!("raise");
    }
    let mut result: HashMap<String, QuestRegion> = HashMap::new();
    for row in rows.as_array().unwrap().iter() {
        if !row.is_object() {
            continue;
        }
        let mut raw_id = __get(&row, "id");
        if raw_id.is_boolean()
            || !isinstance(raw_id, (str, int))
            || __str_of(&raw_id).trim().to_string().is_empty()
        {
            continue;
        }
        let mut regions = __get(&row, "regions");
        if regions.is_array() {
            (include, exclude) = (regions, vec![]);
        } else if regions.is_object() {
            (include, exclude) = (
                __truthy(__get(&regions, "include")) || vec![],
                __truthy(__get(&regions, "exclude")) || vec![],
            );
        } else {
            (include, exclude) = (vec![], vec![]);
        }
        result.insert(
            __str_of(&raw_id).trim().to_string()[unimplemented!()],
            QuestRegion::new(),
        );
    }
    result
}

fn _quest_feed_url() -> String {
    let mut url = QUEST_FEED_URL.trim().to_string();
    if unimplemented!().contains(&urlparse(url).scheme) {
        url
    } else {
        "".to_string()
    }
}

// UNIMPLEMENTED: function _quest_http_url: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:114:0)

// UNIMPLEMENTED: class QuestError: inheritance from Exception is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:120:0)

struct QuestItem {}

impl QuestItem {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:126:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:127:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:128:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:129:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:130:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:131:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:132:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:133:4)

    // UNIMPLEMENTED: decorator @property (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:136:4)
    fn is_orbs(&self) -> bool {
        bool(_ORBS_RE.search(format!(
            "{} {} {}",
            self.reward_type, self.reward, self.title
        )))
    }
}

// UNIMPLEMENTED: function _quest_from_discord: parameter `row` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:140:0)

fn parse_quest_feed(data: Vec<u8>) -> Vec<QuestItem> {
    data = data.removeprefix(unimplemented!());
    if (unimplemented!(), unimplemented!()).contains(&data.lstrip()[unimplemented!()]) {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:186:8)
        let mut payload = serde_json::from_slice::<serde_json::Value>(&data).unwrap();
        let mut rows = payload;
        if payload.is_object() {
            // UNIMPLEMENTED: for...else clause (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:198:12)
            for key in ("quests", "data", "items", "results") {
                if __get(&payload, key).is_array() {
                    rows = &payload[key.as_str().unwrap()];
                    break;
                }
            }
        }
        if !rows.is_array() {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:206:12)
            panic!("raise");
        }
        let mut items: Vec<QuestItem> = vec![];
        for row in rows.as_array().unwrap().iter() {
            if !row.is_object() {
                continue;
            }
            if __get(&row, "config").is_object()
                || __truthy(&row["rewards_config"])
                || __get(&row, "messages").is_object()
            {
                let mut converted = _quest_from_discord(row);
                if converted != () {
                    items.push(converted);
                }
                continue;
            }
            let mut raw_id = __get(&row, "id");
            if raw_id.is_boolean()
                || !isinstance(raw_id, (str, int))
                || __str_of(&raw_id).trim().to_string().is_empty()
            {
                continue;
            }
            items.push(QuestItem::new());
        }
        if __truthy(&rows) && items.is_empty() {
            let mut sample = next(
                rows.as_array()
                    .unwrap()
                    .iter()
                    .filter(|r| r.is_object())
                    .map(|r| r)
                    .collect(),
                (),
            );
            let mut keys = if sample {
                list(sample)[unimplemented!()].join(", ")
            } else {
                "?"
            };
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:239:12)
            panic!("raise");
        }
        return items;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:242:4)
    (_, rss_items) = parse_rss_feed(data);
    rss_items.iter().map(|i| QuestItem::new()).collect()
}

// UNIMPLEMENTED: class QuestFetcher: field `session` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:256:0)

// UNIMPLEMENTED: function get_quest_settings: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:371:0)

// UNIMPLEMENTED: class QuestNotifyMessage: inheritance from discord.ui.LayoutView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:392:0)

// UNIMPLEMENTED: class QuestChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:428:0)

// UNIMPLEMENTED: class QuestRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:448:0)

// UNIMPLEMENTED: class QuestToggleButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:477:0)

// UNIMPLEMENTED: class QuestOrbsOnlyButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:504:0)

// UNIMPLEMENTED: class QuestManualButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:522:0)

// UNIMPLEMENTED: class QuestManualModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:531:0)

// UNIMPLEMENTED: class QuestNotifyPanel: inheritance from discord.ui.LayoutView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:570:0)

struct QuestSupportMixin {}

impl QuestSupportMixin {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:659:4)

    // UNIMPLEMENTED: function quest_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:661:4)

    fn quest_last_error(&self) -> Option<String> {
        Some(if self._quest != () {
            self._quest.last_error
        } else {
            ()
        })
    }

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:669:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:704:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:716:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:739:4)

    // UNIMPLEMENTED: function _quest_channel: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:771:4)

    // UNIMPLEMENTED: decorator @staticmethod (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:785:4)
    // UNIMPLEMENTED: function _quest_mentions: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:785:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:793:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:814:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:851:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:856:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:860:4)
}

fn main() {
    let mut QUEST_MAX_BODY = 16 * 1024 * 1024;
    let mut _ORBS_RE = re::compile("\\borbs?\\b", re.I);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/quest.py:27:0)
    let mut _QUEST_LANG_RE = re::compile("[A-Za-z]{2,3}(?:[-_][A-Za-z0-9]{2,4})?");
}
