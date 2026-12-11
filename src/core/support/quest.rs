//! Discord Quest 通知の取得・UI。元 cogs/support.py から分割。

use std::collections::HashMap;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}
struct __XlateMt19937 {
    mt: [u32; 624],
    index: usize,
}
impl __XlateMt19937 {
    fn from_seed_words(key: &[u32]) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = 19650218u32;
        for i in 1..624 {
            mt[i] = 1812433253u32
                .wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        let mut i: usize = 1;
        let mut j: usize = 0;
        let k = if 624 > key.len() { 624 } else { key.len() };
        for _ in 0..k {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525u32)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941u32)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
        mt[0] = 0x80000000u32;
        Self { mt, index: 624 }
    }
    fn from_u128(mut v: u128) -> Self {
        let mut key = Vec::new();
        while v > 0 {
            key.push((v & 0xffffffff) as u32);
            v >>= 32;
        }
        if key.is_empty() {
            key.push(0);
        }
        Self::from_seed_words(&key)
    }
    fn from_i64(seed: i64) -> Self {
        Self::from_u128(seed.unsigned_abs() as u128)
    }
    fn genrand_u32(&mut self) -> u32 {
        const MAG01: [u32; 2] = [0u32, 0x9908b0dfu32];
        if self.index >= 624 {
            for kk in 0..227 {
                let y = (self.mt[kk] & 0x80000000u32) | (self.mt[kk + 1] & 0x7fffffffu32);
                self.mt[kk] = self.mt[kk + 397] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            }
            for kk in 227..623 {
                let y = (self.mt[kk] & 0x80000000u32) | (self.mt[kk + 1] & 0x7fffffffu32);
                self.mt[kk] = self.mt[kk - 227] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            }
            let y = (self.mt[623] & 0x80000000u32) | (self.mt[0] & 0x7fffffffu32);
            self.mt[623] = self.mt[396] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680u32;
        y ^= (y << 15) & 0xefc60000u32;
        y ^= y >> 18;
        y
    }
    fn genrand_res53(&mut self) -> f64 {
        let a = (self.genrand_u32() >> 5) as f64;
        let b = (self.genrand_u32() >> 6) as f64;
        (a * 67108864.0 + b) * (1.0 / 9007199254740992.0)
    }
    fn getrandbits_u128(&mut self, mut k: u32) -> u128 {
        if k == 0 {
            return 0;
        }
        let mut res: u128 = 0;
        let mut shift: u32 = 0;
        while k > 32 {
            res |= (self.genrand_u32() as u128) << shift;
            shift += 32;
            k -= 32;
        }
        res |= ((self.genrand_u32() >> (32 - k)) as u128) << shift;
        res
    }
    fn randbelow_u128(&mut self, n: u128) -> u128 {
        if n <= 1 {
            return 0;
        }
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits_u128(k);
            if r < n {
                return r;
            }
        }
    }
    fn randbelow(&mut self, n: u64) -> u64 {
        self.randbelow_u128(n as u128) as u64
    }
}
fn __xlate_rng() -> &'static std::sync::Mutex<__XlateMt19937> {
    static RNG: std::sync::OnceLock<std::sync::Mutex<__XlateMt19937>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| {
        let ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        std::sync::Mutex::new(__XlateMt19937::from_i64(ns))
    })
}
fn __xlate_rand_seed(seed: i64) {
    *__xlate_rng().lock().unwrap() = __XlateMt19937::from_i64(seed);
}
fn __xlate_rand_seed_u128(seed: u128) {
    *__xlate_rng().lock().unwrap() = __XlateMt19937::from_u128(seed);
}
fn __xlate_rand_random() -> f64 {
    __xlate_rng().lock().unwrap().genrand_res53()
}
fn __xlate_rand_uniform(a: f64, b: f64) -> f64 {
    a + (b - a) * __xlate_rand_random()
}
fn __xlate_rand_randint(a: i64, b: i64) -> i64 {
    if a > b {
        __xlate_raise("ValueError", "empty range for randrange()".to_string());
    }
    let span: u128 = (b as i128 - a as i128 + 1) as u128;
    let r = __xlate_rng().lock().unwrap().randbelow_u128(span);
    (a as i128 + r as i128) as i64
}
fn __xlate_rand_randrange(start: i64, stop: i64, step: i64) -> i64 {
    if step == 0 {
        __xlate_raise("ValueError", "zero step for randrange()".to_string());
    }
    let width = stop as i128 - start as i128;
    let n = if step > 0 && width > 0 {
        (width + step as i128 - 1) / step as i128
    } else if step < 0 && width < 0 {
        (width + step as i128 + 1) / step as i128
    } else {
        __xlate_raise("ValueError", "empty range for randrange()".to_string());
    };
    let r = __xlate_rng().lock().unwrap().randbelow_u128(n as u128);
    (start as i128 + (step as i128) * (r as i128)) as i64
}
fn __xlate_rand_choice<T: Clone>(xs: &[T]) -> T {
    if xs.is_empty() {
        __xlate_raise(
            "IndexError",
            "Cannot choose from an empty sequence".to_string(),
        );
    }
    let idx = __xlate_rng().lock().unwrap().randbelow(xs.len() as u64) as usize;
    xs[idx].clone()
}
fn __xlate_rand_shuffle<T>(xs: &mut [T]) {
    let mut rng = __xlate_rng().lock().unwrap();
    for i in (1..xs.len()).rev() {
        let j = rng.randbelow((i + 1) as u64) as usize;
        xs.swap(i, j);
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/support/quest.py:5:0)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): _support_int (core/support/quest.py:6:0)

pub use crate::core::support::sns::parse_rss_feed;
pub use crate::core::support::sns::sns_epoch;
// UNIMPLEMENTED: project import `sns` has unresolved symbol(s): SnsError (core/support/quest.py:7:0)

pub use crate::core::support::emojis::FAILED;

pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

pub const QUEST_SECTION: &str = "quest_notify";

pub const QUEST_MAX_SEEN: i64 = 2000;

pub const QUEST_MAX_SEND_PER_CYCLE: i64 = 5;

pub const QUEST_POLL_SECONDS: i64 = 900;

pub const QUEST_USER_AGENT: &str = "SupportBot-QuestNotifier/1.0";

pub const QUEST_FEED_URL: &str = "https://api.discordquest.com/api/quests";

pub const QUEST_REGIONS_URL: &str = "https://api.discordquest.com/api/regions";

pub const QUEST_LANG_SECTIONS: (&str, &str, &str, &str) =
    ("language", "localization", "locale", "lang");

pub const QUEST_LANG_KEYS: (&str, &str, &str, &str, &str) =
    ("language", "locale", "lang", "code", "value");

// UNIMPLEMENTED: function quest_language_countries: return type annotation has no Rust equivalent in v1 (core/support/quest.py:46:0)

pub struct QuestRegion {}
impl QuestRegion {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/quest.py:56:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/quest.py:57:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/quest.py:58:4)
    // UNIMPLEMENTED: function `available_in` has unannotated parameter(s): countries (core/support/quest.py:60:4)
}

// UNIMPLEMENTED: function `_quest_country` has unannotated parameter(s): value (core/support/quest.py:70:0)

pub fn parse_quest_regions(data: Vec<u8>) -> HashMap<String, QuestRegion> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (payload) escape into enclosing scope (core/support/quest.py:79:4)
    let mut rows = if payload.is_object() {
        payload.get("quests")
    } else {
        payload
    };
    if !(rows.is_array()) {
        __xlate_raise(
            "QuestError",
            format!("{}", "リージョン情報の形式を認識できませんでした。"),
        );
    }
    let mut result: HashMap<String, QuestRegion> = HashMap::new();
    for row in rows {
        if !(row.is_object()) {
            continue;
        }
        let mut raw_id = row.get("id");
        if raw_id.is_boolean()
            || !(isinstance(raw_id, (str, int)))
            || !(!format!("{}", raw_id).trim().to_string().is_empty())
        {
            continue;
        }
        let mut regions = row.get("regions");
        if regions.is_array() {
            let (mut include, mut exclude) = (regions, vec![]);
        } else if regions.is_object() {
            let (mut include, mut exclude) = (
                regions.get("include") || !vec![].is_empty(),
                regions.get("exclude") || !vec![].is_empty(),
            );
        } else {
            let (mut include, mut exclude) = (vec![], vec![]);
        }
        result.insert(
            __xlate_str_index(
                &format!("{}", raw_id).trim().to_string(),
                todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
            ),
            QuestRegion::new(),
        );
    }
    result
}

pub fn _quest_feed_url() -> String {
    let mut url = QUEST_FEED_URL.trim().to_string();
    if todo!("UNIMPLEMENTED: expression Set is not supported in v1").contains(&urlparse(url).scheme)
    {
        url
    } else {
        ""
    }
}

// UNIMPLEMENTED: function `_quest_http_url` has unannotated parameter(s): value (core/support/quest.py:114:0)

// UNIMPLEMENTED: class QuestError: inheritance from Exception is not supported in v1 (core/support/quest.py:120:0)

#[derive(Clone, Debug, PartialEq)]
pub struct QuestItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub reward: String,
    pub reward_type: String,
    pub game: String,
    pub ends_at: Option<String>,
    pub image: Option<String>,
}
impl std::fmt::Display for QuestItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "QuestItem(")?;
        write!(
            __f,
            "id='{}'",
            self.id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "title='{}'",
            self.title.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "url='{}'",
            self.url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "reward='{}'",
            self.reward.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "reward_type='{}'",
            self.reward_type.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "game='{}'",
            self.game.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "ends_at={:?}", self.ends_at)?;
        write!(__f, ", ")?;
        write!(__f, "image={:?}", self.image)?;
        write!(__f, ")")
    }
}
impl QuestItem {
    pub fn new(
        id: String,
        title: String,
        url: String,
        reward: String,
        reward_type: String,
        game: String,
        ends_at: Option<String>,
        image: Option<String>,
    ) -> Self {
        Self {
            id,
            title,
            url,
            reward,
            reward_type,
            game,
            ends_at,
            image,
        }
    }
    // UNIMPLEMENTED: decorator `@property` is unsupported by default (core/support/quest.py:136:4)
    pub fn is_orbs(&self) -> bool {
        _ORBS_RE.search(format!(
            "{} {} {}",
            self.reward_type, self.reward, self.title
        ))
    }
}

// UNIMPLEMENTED: function `_quest_from_discord` has unannotated parameter(s): row (core/support/quest.py:140:0)

pub fn parse_quest_feed(data: Vec<u8>) -> Vec<QuestItem> {
    data = data.removeprefix(todo!(
        "UNIMPLEMENTED: literal of type bytes is not supported in v1"
    ));
    if (
        todo!("UNIMPLEMENTED: literal of type bytes is not supported in v1"),
        todo!("UNIMPLEMENTED: literal of type bytes is not supported in v1"),
    )
        .contains(&data.lstrip()[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")])
    {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (payload) escape into enclosing scope (core/support/quest.py:186:8)
        let mut rows = payload;
        if payload.is_object() {
            // UNIMPLEMENTED: `for ... else` is unsupported (core/support/quest.py:198:12)
        }
        if !(rows.is_array()) {
            __xlate_raise(
                "QuestError",
                format!(
                    "{}",
                    "JSONは配列、または {\"quests\": [...]} の形式にしてください。"
                ),
            );
        }
        let mut items: Vec<QuestItem> = vec![];
        for row in rows {
            if !(row.is_object()) {
                continue;
            }
            if row.get("config").is_object()
                || row.contains(&"rewards_config")
                || row.get("messages").is_object()
            {
                let mut converted = _quest_from_discord(row);
                if converted.is_some() {
                    items.push(converted);
                }
                continue;
            }
            let mut raw_id = row.get("id");
            if raw_id.is_boolean()
                || !(isinstance(raw_id, (str, int)))
                || !(!format!("{}", raw_id).trim().to_string().is_empty())
            {
                continue;
            }
            items.push(QuestItem::new(
                __xlate_str_index(
                    &format!("{}", raw_id).trim().to_string(),
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                ),
                __xlate_str_index(
                    &(if row.get("title")
                        || row.get("name")
                        || row.get("quest_name")
                        || !"".is_empty()
                    {
                        "True"
                    } else {
                        "False"
                    })
                    .to_string()
                    .trim()
                    .to_string(),
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                ),
                _quest_http_url(row.get("url")).is_some() || !"".is_empty(),
                __xlate_str_index(
                    &(if row.get("reward") || !"".is_empty() {
                        "True"
                    } else {
                        "False"
                    })
                    .to_string()
                    .trim()
                    .to_string(),
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                ),
                __xlate_str_index(
                    &(if row.get("reward_type") || !"".is_empty() {
                        "True"
                    } else {
                        "False"
                    })
                    .to_string()
                    .trim()
                    .to_string(),
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                ),
                __xlate_str_index(
                    &(if row.get("game") || !"".is_empty() {
                        "True"
                    } else {
                        "False"
                    })
                    .to_string()
                    .trim()
                    .to_string(),
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                ),
                if row.get("ends_at") {
                    format!("{}", row["ends_at"])
                } else {
                    ()
                },
                _quest_http_url(row.get("image")),
            ));
        }
        if rows && !(!items.is_empty()) {
            let mut sample = next(rows.into_iter().filter(|r| r.is_object()).map(|r| r), ());
            let mut keys = if sample {
                sample.into_iter().collect::<Vec<_>>()
                    [todo!("UNIMPLEMENTED: expression Slice is not supported in v1")]
                .join(", ")
            } else {
                "?"
            };
            __xlate_raise(
                "QuestError",
                format!(
                    "{}",
                    format!(
                        "Questの形式を認識できませんでした（先頭項目のキー: {}）。",
                        keys
                    )
                ),
            );
        }
        return items;
    }
    // UNIMPLEMENTED: except handler for unmodeled exception `SnsError` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/quest.py:242:4)
    rss_items
        .into_iter()
        .map(|i| {
            QuestItem::new(
                i.id[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")],
                i.title.splitlines()
                    || !vec!["".to_string()].is_empty()[0 as usize]
                        [todo!("UNIMPLEMENTED: expression Slice is not supported in v1")],
                _quest_http_url(i.url).is_some() || !"".is_empty(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
                (),
                (),
            )
        })
        .collect()
}

// UNIMPLEMENTED: class QuestFetcher: field `session` has no usable type annotation (from the __init__ parameter) (core/support/quest.py:256:0)

// UNIMPLEMENTED: function `get_quest_settings` has unannotated parameter(s): store (core/support/quest.py:371:0)

// UNIMPLEMENTED: class QuestNotifyMessage: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/quest.py:392:0)

// UNIMPLEMENTED: class QuestChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/quest.py:428:0)

// UNIMPLEMENTED: class QuestRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (core/support/quest.py:448:0)

// UNIMPLEMENTED: class QuestToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/quest.py:477:0)

// UNIMPLEMENTED: class QuestOrbsOnlyButton: inheritance from discord.ui.Button is not supported in v1 (core/support/quest.py:504:0)

// UNIMPLEMENTED: class QuestManualButton: inheritance from discord.ui.Button is not supported in v1 (core/support/quest.py:522:0)

// UNIMPLEMENTED: class QuestManualModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/quest.py:531:0)

// UNIMPLEMENTED: class QuestNotifyPanel: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/quest.py:570:0)

pub struct QuestSupportMixin {}
impl QuestSupportMixin {
    // UNIMPLEMENTED: function quest_lock: return type annotation has no Rust equivalent in v1 (core/support/quest.py:661:4)
    pub fn quest_last_error(&self) -> Option<String> {
        Some(if self._quest.is_some() {
            self._quest.last_error
        } else {
            ()
        })
    }
    // UNIMPLEMENTED: function `quest_guild_language` has unannotated parameter(s): guild (core/support/quest.py:669:4)
    // UNIMPLEMENTED: function `quest_language_label` has unannotated parameter(s): guild (core/support/quest.py:704:4)
    // UNIMPLEMENTED: function `show_quest_notify_settings` has unannotated parameter(s): interaction (core/support/quest.py:716:4)
    // UNIMPLEMENTED: function `show_quest_manual` has unannotated parameter(s): interaction (core/support/quest.py:739:4)
    // UNIMPLEMENTED: function `_quest_channel` has unannotated parameter(s): guild, settings (core/support/quest.py:771:4)
    // UNIMPLEMENTED: decorator `@staticmethod` is unsupported by default (core/support/quest.py:785:4)
    // UNIMPLEMENTED: function _quest_mentions: return type annotation has no Rust equivalent in v1 (core/support/quest.py:785:4)
    // UNIMPLEMENTED: function `quest_send_manual` has unannotated parameter(s): guild (core/support/quest.py:793:4)
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=QUEST_POLL_SECONDS)` is unsupported by default (core/support/quest.py:814:4)
    pub async fn quest_poll(&self) {
        if self._quest.is_none() || !(!_quest_feed_url().is_empty()) {
            return;
        }
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/quest.py:818:8)
        if !(targets) {
            return;
        }
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        // UNIMPLEMENTED: except handler for unmodeled exception `QuestError` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/quest.py:837:8)
        for (guild, settings) in targets {
            // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/quest.py:844:12)
        }
    }
    // UNIMPLEMENTED: decorator `@quest_poll.before_loop` is unsupported by default (core/support/quest.py:851:4)
    pub async fn _quest_poll_before(&self) {
        (self.bot.wait_until_ready()).await;
    }
    // UNIMPLEMENTED: decorator `@quest_poll.error` is unsupported by default (core/support/quest.py:856:4)
    pub async fn _quest_poll_error(&self, error: BaseException) {
        logger.error("Quest通知の巡回ループが異常終了しました");
    }
    // UNIMPLEMENTED: function `_quest_poll_guild` has unannotated parameter(s): guild, store, settings (core/support/quest.py:860:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut QUEST_MAX_BODY = 16 * 1024 * 1024;
        let mut _ORBS_RE = re.compile("\\borbs?\\b", re.I);
        // UNIMPLEMENTED: annotated assignment `QUEST_LANGUAGE_COUNTRIES` has an unsupported type annotation (core/support/quest.py:27:0)
        let mut _QUEST_LANG_RE = re.compile("[A-Za-z]{2,3}(?:[-_][A-Za-z0-9]{2,4})?");
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
