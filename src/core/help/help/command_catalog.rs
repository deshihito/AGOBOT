//! Bot に登録されているコマンドを調べて、共通の「コマンドカタログ」を作る。
//!
//! カタログは /help と、Web サイト向けの書き出し（tools/export_commands.py）の両方で使う。
//! コマンド名・種類・説明・オプション・権限・サーバー限定かどうか・別名は Bot から自動で読み取り、
//! カテゴリ・使い方・非表示・ガイドなど人が決める情報は core/help/help/command_meta.py から合わせる。
//!
//! 形式（TYPETA の Web サイトと合意したもの）::
//!
//!     {
//!       "generated_at": "2026-10-12T03:00:00+00:00",
//!       "categories": [{"id", "label", "description", "guide"}],
//!       "commands": [{
//!         "name": "wallet history",        # グループ名を含めた名前（先頭の / や ! は付けない）
//!         "kind": "slash" | "prefix",
//!         "category": "economy",
//!         "summary": "…", "usage": "/wallet history",
//!         "options": [{"name", "type", "required", "description"}],
//!         "permissions": ["manage_messages", …],   # Discord の権限名。Bot の持ち主だけなら "owner"
//!         "guild_only": true, "aliases": [], "hidden": false,
//!         "guide": "Markdown" | null
//!       }]
//!     }

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

macro_rules! __xlate_flag_type {
    ($name:ident, $kind:literal, $(($flag:literal, $bit:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        struct $name { value: i64 }
        impl $name {
            fn new(value: i64) -> Self { Self { value } }
            fn from_flags(__flags: Vec<(&str, bool)>) -> Self {
                let mut __v: i64 = 0;
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { __v |= __bit; } else { __v &= !__bit; }
                }
                Self { value: __v }
            }
            fn with_flags(mut self, __flags: Vec<(&str, bool)>) -> Self {
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { self.value |= __bit; } else { self.value &= !__bit; }
                }
                self
            }
            fn get_value(&self) -> i64 { self.value }
            fn get_flag(&self, __n: &str) -> bool {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                self.value & __bit == __bit
            }
            fn set_flag(&mut self, __n: &str, __on: bool) {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                if __on { self.value |= __bit; } else { self.value &= !__bit; }
            }
            fn flag_items(&self) -> Vec<(String, bool)> {
                vec![$(( $flag.to_string(), self.value & ($bit as i64) == ($bit as i64) )),+]
            }
            fn is_truthy(&self) -> bool { self.value != 0 }
        }
        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, __o: Self) -> Self { Self { value: self.value | __o.value } }
        }
        impl std::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, __o: Self) -> Self { Self { value: self.value & __o.value } }
        }
        impl std::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, __o: Self) -> Self { Self { value: self.value ^ __o.value } }
        }
        impl std::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self { Self { value: !self.value } }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(__f, "<{} value={}>", stringify!($name).trim_start_matches("__Xlate"), self.value)
            }
        }
    };
}
__xlate_flag_type!(
    __XlatePermissions,
    "permission",
    ("create_instant_invite", 1),
    ("kick_members", 2),
    ("ban_members", 4),
    ("administrator", 8),
    ("manage_channels", 16),
    ("manage_guild", 32),
    ("add_reactions", 64),
    ("view_audit_log", 128),
    ("priority_speaker", 256),
    ("stream", 512),
    ("read_messages", 1024),
    ("view_channel", 1024),
    ("send_messages", 2048),
    ("send_tts_messages", 4096),
    ("manage_messages", 8192),
    ("embed_links", 16384),
    ("attach_files", 32768),
    ("read_message_history", 65536),
    ("mention_everyone", 131072),
    ("external_emojis", 262144),
    ("use_external_emojis", 262144),
    ("view_guild_insights", 524288),
    ("connect", 1048576),
    ("speak", 2097152),
    ("mute_members", 4194304),
    ("deafen_members", 8388608),
    ("move_members", 16777216),
    ("use_voice_activation", 33554432),
    ("change_nickname", 67108864),
    ("manage_nicknames", 134217728),
    ("manage_roles", 268435456),
    ("manage_permissions", 268435456),
    ("manage_webhooks", 536870912),
    ("manage_expressions", 1073741824),
    ("manage_emojis", 1073741824),
    ("manage_emojis_and_stickers", 1073741824),
    ("use_application_commands", 2147483648),
    ("request_to_speak", 4294967296),
    ("manage_events", 8589934592),
    ("manage_threads", 17179869184),
    ("create_public_threads", 34359738368),
    ("create_private_threads", 68719476736),
    ("external_stickers", 137438953472),
    ("use_external_stickers", 137438953472),
    ("send_messages_in_threads", 274877906944),
    ("use_embedded_activities", 549755813888),
    ("moderate_members", 1099511627776),
    ("view_creator_monetization_analytics", 2199023255552),
    ("use_soundboard", 4398046511104),
    ("create_expressions", 8796093022208),
    ("create_events", 17592186044416),
    ("use_external_sounds", 35184372088832),
    ("send_voice_messages", 70368744177664),
    ("set_voice_channel_status", 281474976710656),
    ("send_polls", 562949953421312),
    ("create_polls", 562949953421312),
    ("use_external_apps", 1125899906842624),
    ("pin_messages", 2251799813685248),
    ("bypass_slowmode", 4503599627370496)
);
impl __XlatePermissions {
    fn all() -> Self {
        Self::new(8866461766385663)
    }
    fn none() -> Self {
        Self::new(0)
    }
    fn general() -> Self {
        Self::new(10996995851440)
    }
    fn membership() -> Self {
        Self::new(1099712954375)
    }
    fn text() -> Self {
        Self::new(8515152769448000)
    }
    fn voice() -> Self {
        Self::new(321607217185536)
    }
    fn stage() -> Self {
        Self::new(4294967296)
    }
    fn stage_moderator() -> Self {
        Self::new(20971536)
    }
    fn elevated() -> Self {
        Self::new(1118570553406)
    }
    fn apps() -> Self {
        Self::new(1126451810140160)
    }
    fn events() -> Self {
        Self::new(17600775979008)
    }
    fn advanced() -> Self {
        Self::new(8)
    }
    fn all_channel() -> Self {
        Self::new(8555290110197585)
    }
    fn is_subset(&self, __o: Self) -> bool {
        self.value & __o.value == self.value
    }
    fn is_superset(&self, __o: Self) -> bool {
        self.value & __o.value == __o.value
    }
    fn is_strict_subset(&self, __o: Self) -> bool {
        self.is_subset(__o) && self.value != __o.value
    }
    fn is_strict_superset(&self, __o: Self) -> bool {
        self.is_superset(__o) && self.value != __o.value
    }
    fn update(&mut self, __flags: Vec<(&str, bool)>) {
        *self = self.with_flags(__flags);
    }
    fn handle_overwrite(&mut self, __allow: i64, __deny: i64) {
        self.value = (self.value & !__deny) | __allow;
    }
}
__xlate_flag_type!(
    __XlateIntents,
    "flag",
    ("guilds", 1),
    ("members", 2),
    ("moderation", 4),
    ("bans", 4),
    ("emojis", 8),
    ("emojis_and_stickers", 8),
    ("expressions", 8),
    ("integrations", 16),
    ("webhooks", 32),
    ("invites", 64),
    ("voice_states", 128),
    ("presences", 256),
    ("messages", 4608),
    ("guild_messages", 512),
    ("dm_messages", 4096),
    ("reactions", 9216),
    ("guild_reactions", 1024),
    ("dm_reactions", 8192),
    ("typing", 18432),
    ("guild_typing", 2048),
    ("dm_typing", 16384),
    ("message_content", 32768),
    ("guild_scheduled_events", 65536),
    ("auto_moderation", 3145728),
    ("auto_moderation_configuration", 1048576),
    ("auto_moderation_execution", 2097152),
    ("polls", 50331648),
    ("guild_polls", 16777216),
    ("dm_polls", 33554432)
);
impl __XlateIntents {
    fn all() -> Self {
        Self::new(53608447)
    }
    fn default_intents() -> Self {
        Self::new(53575421)
    }
    fn none() -> Self {
        Self::new(0)
    }
}
__xlate_flag_type!(
    __XlateMessageFlags,
    "flag",
    ("crossposted", 1),
    ("is_crossposted", 2),
    ("suppress_embeds", 4),
    ("source_message_deleted", 8),
    ("urgent", 16),
    ("has_thread", 32),
    ("ephemeral", 64),
    ("loading", 128),
    ("failed_to_mention_some_roles_in_thread", 256),
    ("suppress_notifications", 4096),
    ("silent", 4096),
    ("voice", 8192),
    ("forwarded", 16384),
    ("components_v2", 32768)
);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct __XlatePermissionOverwrite {
    allow: i64,
    deny: i64,
}
impl __XlatePermissionOverwrite {
    fn new() -> Self {
        Self { allow: 0, deny: 0 }
    }
    fn from_flags(__flags: Vec<(&str, Option<bool>)>) -> Self {
        let mut __s = Self::new();
        __s.update(__flags);
        __s
    }
    fn from_pair(__allow: __XlatePermissions, __deny: __XlatePermissions) -> Self {
        Self {
            allow: __allow.value,
            deny: __deny.value,
        }
    }
    fn pair(&self) -> (__XlatePermissions, __XlatePermissions) {
        (
            __XlatePermissions::new(self.allow),
            __XlatePermissions::new(self.deny),
        )
    }
    fn is_empty(&self) -> bool {
        self.allow == 0 && self.deny == 0
    }
    fn get_flag(&self, __n: &str) -> Option<bool> {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        if self.allow & __bit != 0 {
            Some(true)
        } else if self.deny & __bit != 0 {
            Some(false)
        } else {
            None
        }
    }
    fn set_flag(&mut self, __n: &str, __v: Option<bool>) {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        match __v {
            Some(true) => {
                self.allow |= __bit;
                self.deny &= !__bit;
            }
            Some(false) => {
                self.deny |= __bit;
                self.allow &= !__bit;
            }
            None => {
                self.allow &= !__bit;
                self.deny &= !__bit;
            }
        }
    }
    fn update(&mut self, __flags: Vec<(&str, Option<bool>)>) {
        for (__n, __v) in __flags {
            // PermissionOverwrite raises ValueError for unknown names.
            if __XlatePermissions::new(0)
                .flag_items()
                .iter()
                .all(|(__f, _)| __f != __n)
            {
                __xlate_raise("ValueError", format!("no permission called {}.", __n));
            }
            self.set_flag(__n, __v);
        }
    }
}
impl std::fmt::Display for __XlatePermissionOverwrite {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<PermissionOverwrite allow={} deny={}>",
            self.allow, self.deny
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct __XlateDiscordObject {
    id: i64,
}
impl __XlateDiscordObject {
    fn new(id: i64) -> Self {
        Self { id }
    }
    fn get_id(&self) -> i64 {
        self.id
    }
}
impl std::fmt::Display for __XlateDiscordObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<Object id={} type=<class 'discord.object.Object'>>",
            self.id
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
enum __XlateMentionSet {
    Default,
    All,
    None_,
    Ids(Vec<i64>),
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateAllowedMentions {
    everyone: Option<bool>,
    users: __XlateMentionSet,
    roles: __XlateMentionSet,
    replied_user: Option<bool>,
}
impl __XlateAllowedMentions {
    fn new(
        everyone: Option<bool>,
        users: __XlateMentionSet,
        roles: __XlateMentionSet,
        replied_user: Option<bool>,
    ) -> Self {
        Self {
            everyone,
            users,
            roles,
            replied_user,
        }
    }
    fn all() -> Self {
        Self::new(
            Some(true),
            __XlateMentionSet::All,
            __XlateMentionSet::All,
            Some(true),
        )
    }
    fn none() -> Self {
        Self::new(
            Some(false),
            __XlateMentionSet::None_,
            __XlateMentionSet::None_,
            Some(false),
        )
    }
    fn get_everyone(&self) -> bool {
        self.everyone.unwrap_or(true)
    }
    fn get_replied_user(&self) -> bool {
        self.replied_user.unwrap_or(true)
    }
    fn merge(&self, __o: Self) -> Self {
        Self {
            everyone: if __o.everyone.is_none() {
                self.everyone
            } else {
                __o.everyone
            },
            users: if __o.users == __XlateMentionSet::Default {
                self.users.clone()
            } else {
                __o.users
            },
            roles: if __o.roles == __XlateMentionSet::Default {
                self.roles.clone()
            } else {
                __o.roles
            },
            replied_user: if __o.replied_user.is_none() {
                self.replied_user
            } else {
                __o.replied_user
            },
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __parse: Vec<serde_json::Value> = Vec::new();
        let mut __m = serde_json::Map::new();
        if self.get_everyone() {
            __parse.push(serde_json::json!("everyone"));
        }
        match &self.users {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("users"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "users".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        match &self.roles {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("roles"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "roles".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        if self.get_replied_user() {
            __m.insert("replied_user".to_string(), serde_json::json!(true));
        }
        __m.insert("parse".to_string(), serde_json::Value::Array(__parse));
        serde_json::Value::Object(__m)
    }
}
impl std::fmt::Display for __XlateAllowedMentions {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "AllowedMentions(everyone={}, replied_user={})",
            self.get_everyone(),
            self.get_replied_user()
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateDiscordFile {
    data: Vec<u8>,
    filename: String,
    spoiler: bool,
    description: Option<String>,
    original_pos: usize,
}
impl __XlateDiscordFile {
    fn __finish(
        __data: Vec<u8>,
        __filename: Option<String>,
        __default_name: String,
        __spoiler: Option<bool>,
        __description: Option<String>,
        __pos: usize,
    ) -> Self {
        let __name = __filename.unwrap_or(__default_name);
        let mut __stripped = __name.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        let __filename_spoiler = __stripped != __name;
        Self {
            data: __data,
            filename: __stripped.to_string(),
            spoiler: __spoiler.unwrap_or(__filename_spoiler),
            description: __description,
            original_pos: __pos,
        }
    }
    fn from_bytesio(
        __fp: __XlateBytesIO,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __pos = __fp.pos;
        Self::__finish(
            __fp.buf,
            __filename,
            "untitled".to_string(),
            __spoiler,
            __description,
            __pos,
        )
    }
    fn from_path(
        __path: String,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __data = match std::fs::read(&__path) {
            Ok(__d) => __d,
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => __xlate_raise(
                "FileNotFoundError",
                format!("[Errno 2] No such file or directory: '{}'", __path),
            ),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        };
        let __default = __path.rsplit('/').next().unwrap_or(&__path).to_string();
        Self::__finish(__data, __filename, __default, __spoiler, __description, 0)
    }
    fn get_filename(&self) -> String {
        if self.spoiler {
            format!("SPOILER_{}", self.filename)
        } else {
            self.filename.clone()
        }
    }
    fn set_filename(&mut self, __v: String) {
        let mut __stripped = __v.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        self.spoiler = __stripped != __v;
        self.filename = __stripped.to_string();
    }
    fn get_uri(&self) -> String {
        format!("attachment://{}", self.get_filename())
    }
    fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    fn to_dict(&self, __index: i64) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(__index));
        __m.insert(
            "filename".to_string(),
            serde_json::json!(self.get_filename()),
        );
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::json!(__d));
        }
        serde_json::Value::Object(__m)
    }
    fn reset(&mut self) {}
    fn close(&mut self) {}
}
impl std::fmt::Display for __XlateDiscordFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<File filename={:?}>", self.get_filename())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct __XlateClientTimeout {
    total: Option<f64>,
    connect: Option<f64>,
    sock_read: Option<f64>,
    sock_connect: Option<f64>,
    ceil_threshold: f64,
}
impl __XlateClientTimeout {
    fn new(
        total: Option<f64>,
        connect: Option<f64>,
        sock_read: Option<f64>,
        sock_connect: Option<f64>,
        ceil_threshold: f64,
    ) -> Self {
        Self {
            total,
            connect,
            sock_read,
            sock_connect,
            ceil_threshold,
        }
    }
    fn get_total(&self) -> Option<f64> {
        self.total
    }
    fn get_connect(&self) -> Option<f64> {
        self.connect
    }
    fn get_sock_read(&self) -> Option<f64> {
        self.sock_read
    }
    fn get_sock_connect(&self) -> Option<f64> {
        self.sock_connect
    }
    fn get_ceil_threshold(&self) -> f64 {
        self.ceil_threshold
    }
}
impl std::fmt::Display for __XlateClientTimeout {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ClientTimeout(total={:?}, connect={:?}, sock_read={:?}, sock_connect={:?}, ceil_threshold={:?})",
            self.total, self.connect, self.sock_read, self.sock_connect, self.ceil_threshold)
    }
}

#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateTimedelta {
    total_us: i128,
}
impl __XlateTimedelta {
    fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    fn from_parts(
        days: i64,
        seconds: i64,
        microseconds: i64,
        milliseconds: i64,
        minutes: i64,
        hours: i64,
        weeks: i64,
    ) -> Self {
        Self {
            total_us: (weeks as i128) * 604_800_000_000
                + (days as i128) * 86_400_000_000
                + (hours as i128) * 3_600_000_000
                + (minutes as i128) * 60_000_000
                + (seconds as i128) * 1_000_000
                + (milliseconds as i128) * 1_000
                + (microseconds as i128),
        }
    }
    fn from_parts_f64(
        days: f64,
        seconds: f64,
        microseconds: f64,
        milliseconds: f64,
        minutes: f64,
        hours: f64,
        weeks: f64,
    ) -> Self {
        let total_us = weeks * 604_800_000_000.0
            + days * 86_400_000_000.0
            + hours * 3_600_000_000.0
            + minutes * 60_000_000.0
            + seconds * 1_000_000.0
            + milliseconds * 1_000.0
            + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 {
            __xlate_raise(
                "OverflowError",
                "days=999999999; seconds=0; microseconds=0".to_string(),
            );
        }
        Self {
            total_us: total_us.round_ties_even() as i128,
        }
    }
    fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    fn microseconds(&self) -> i64 {
        (self.total_us.rem_euclid(1_000_000)) as i64
    }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us + rhs.total_us,
        }
    }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us - rhs.total_us,
        }
    }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            total_us: -self.total_us,
        }
    }
}
impl std::fmt::Display for __XlateTimedelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.total_us.div_euclid(86_400_000_000);
        let rem = self.total_us.rem_euclid(86_400_000_000);
        let secs = rem / 1_000_000;
        let us = rem % 1_000_000;
        let hh = secs / 3600;
        let mm = (secs % 3600) / 60;
        let ss = secs % 60;
        if d != 0 {
            let unit = if d == 1 || d == -1 { "day" } else { "days" };
            if us != 0 {
                write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us)
            } else {
                write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss)
            }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDate {
    year: i64,
    month: i64,
    day: i64,
}
impl __XlateDate {
    fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            __xlate_raise("ValueError", "date out of range".to_string());
        }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if day < 1 || day > dim {
            __xlate_raise("ValueError", "day is out of range for month".to_string());
        }
        Self { year, month, day }
    }
    fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 {
            __xlate_raise("OverflowError", "date value out of range".to_string());
        }
        let z = ord + 305;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let y = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta {
        __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0)
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() + rhs.days())
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() - rhs.days())
    }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct __XlateTimezone {
    offset_min: i64,
}
impl __XlateTimezone {
    fn utc() -> Self {
        Self { offset_min: 0 }
    }
    fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDatetime {
    date: __XlateDate,
    hour: i64,
    minute: i64,
    second: i64,
    microsecond: i64,
    offset_min: Option<i64>,
}
impl __XlateDatetime {
    fn new(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        microsecond: i64,
        tz: Option<__XlateTimezone>,
    ) -> Self {
        if !(0..24).contains(&hour)
            || !(0..60).contains(&minute)
            || !(0..60).contains(&second)
            || !(0..1_000_000).contains(&microsecond)
        {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    fn isoformat(&self) -> String {
        let base = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        );
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else {
            base
        };
        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };
                let a = off.abs();
                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }
            None => base,
        }
    }
    fn isoformat_sep_timespec(&self, sep: &str, timespec: &str) -> String {
        let time = match timespec {
            "hours" => format!("{:02}", self.hour),

            "minutes" => format!("{:02}:{:02}", self.hour, self.minute),

            "seconds" => format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second),

            "milliseconds" => format!(
                "{:02}:{:02}:{:02}.{:03}",
                self.hour,
                self.minute,
                self.second,
                self.microsecond / 1000
            ),

            "microseconds" => format!(
                "{:02}:{:02}:{:02}.{:06}",
                self.hour, self.minute, self.second, self.microsecond
            ),

            "auto" => {
                if self.microsecond != 0 {
                    format!(
                        "{:02}:{:02}:{:02}.{:06}",
                        self.hour, self.minute, self.second, self.microsecond
                    )
                } else {
                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
                }
            }

            _ => __xlate_raise(
                "ValueError",
                format!("Unknown timespec value: {}", timespec),
            ),
        };

        let base = format!(
            "{:04}-{:02}-{:02}{}{}",
            self.date.year, self.date.month, self.date.day, sep, time
        );

        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }

            None => base,
        }
    }

    fn date(&self) -> __XlateDate {
        self.date
    }
    fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
        let off = tz.map(|t| t.offset_min).unwrap_or(0);
        let total = ts + (off * 60) as f64;
        let days = total.div_euclid(86400.0) as i64;
        let rem = total.rem_euclid(86400.0);
        let date = __XlateDate::from_ordinal(days + 719163);
        let hour = (rem / 3600.0) as i64;
        let minute = ((rem % 3600.0) / 60.0) as i64;
        let second = (rem % 60.0) as i64;
        let microsecond = ((rem.fract()) * 1_000_000.0).round() as i64 % 1_000_000;
        Self {
            date,
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    fn fromisoformat(s: &str) -> Self {
        let bad =
            || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 {
            bad();
        }
        let year: i64 = dp[0].parse().unwrap_or_else(|_| bad());
        let month: i64 = dp[1].parse().unwrap_or_else(|_| bad());
        let day: i64 = dp[2].parse().unwrap_or_else(|_| bad());
        let (mut hour, mut minute, mut second, mut microsecond) = (0i64, 0i64, 0i64, 0i64);
        let mut offset_min: Option<i64> = None;
        if let Some(rest) = rest {
            let mut time_part = rest;
            if let Some(stripped) = time_part.strip_suffix('Z') {
                offset_min = Some(0);
                time_part = stripped;
            } else if let Some(pos) = time_part.rfind(|c| c == '+' || c == '-') {
                if pos > 0 {
                    let (tp, off) = time_part.split_at(pos);
                    let sign = if off.starts_with('-') { -1 } else { 1 };
                    let off = &off[1..];
                    let parts: Vec<&str> = off.split(':').collect();
                    let oh: i64 = parts[0].parse().unwrap_or_else(|_| bad());
                    let om: i64 = if parts.len() > 1 {
                        parts[1].parse().unwrap_or_else(|_| bad())
                    } else {
                        0
                    };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 {
                bad();
            }
            hour = tp[0].parse().unwrap_or_else(|_| bad());
            minute = tp[1].parse().unwrap_or_else(|_| bad());
            if tp.len() == 3 {
                let (sec, frac) = match tp[2].split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (tp[2], None),
                };
                second = sec.parse().unwrap_or_else(|_| bad());
                if let Some(frac) = frac {
                    let mut f = frac.to_string();
                    while f.len() < 6 {
                        f.push('0');
                    }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min,
        }
    }
    fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    fn strftime(&self, fmt: &str) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('Y') => out.push_str(&format!("{:04}", self.date.year)),
                Some('m') => out.push_str(&format!("{:02}", self.date.month)),
                Some('d') => out.push_str(&format!("{:02}", self.date.day)),
                Some('H') => out.push_str(&format!("{:02}", self.hour)),
                Some('M') => out.push_str(&format!("{:02}", self.minute)),
                Some('S') => out.push_str(&format!("{:02}", self.second)),
                Some('f') => out.push_str(&format!("{:06}", self.microsecond)),
                Some('z') => {
                    if let Some(off) = self.offset_min {
                        let sign = if off < 0 { '-' } else { '+' };
                        let a = off.abs();
                        out.push_str(&format!("{}{:02}{:02}", sign, a / 60, a % 60));
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        }
        out
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn add(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() + rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        let diff_us = ((self.timestamp() - rhs.timestamp()) * 1_000_000.0).round() as i128;
        __XlateTimedelta { total_us: diff_us }
    }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
}
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
}

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/help/help/command_catalog.py:27:0)

// UNIMPLEMENTED: import `typing` has runtime use (typing) and is not erased (core/help/help/command_catalog.py:28:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/help/help/command_catalog.py:31:0)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/help/help/command_catalog.py:33:0)

// project import `core.help.help` resolved via crate::

pub const KINDS: (&str, &str) = ("slash", "prefix");

pub const PREFIX: &str = "!";

pub fn __data_OTHER_CATEGORY() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&("other")).unwrap(),
                ),
                (
                    ("label").to_string(),
                    serde_json::to_value(&("その他")).unwrap(),
                ),
                (
                    ("description").to_string(),
                    serde_json::to_value(&("まだカテゴリが決まっていないコマンドです。")).unwrap(),
                ),
                (("guide").to_string(), serde_json::to_value(&(())).unwrap()),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const PERMISSION_LABELS: &[(&str, &str)] = &[
    ("administrator", "管理者"),
    ("manage_guild", "サーバー管理"),
    ("manage_channels", "チャンネルの管理"),
    ("manage_messages", "メッセージの管理"),
    ("manage_roles", "ロールの管理"),
    ("manage_webhooks", "ウェブフックの管理"),
    ("moderate_members", "メンバーをタイムアウト"),
    ("kick_members", "メンバーをキック"),
    ("ban_members", "メンバーをBAN"),
    ("view_channel", "チャンネルを見る"),
    ("send_messages", "メッセージの送信"),
    ("embed_links", "埋め込みリンク"),
    ("attach_files", "ファイルの添付"),
    ("add_reactions", "リアクションの追加"),
    ("read_message_history", "メッセージ履歴を読む"),
    ("connect", "ボイスチャンネルに接続"),
    ("speak", "ボイスチャンネルで発言"),
    ("owner", "Bot の持ち主"),
    ("bot_admin", "Bot の管理者"),
];

pub const TYPE_LABELS: &[(&str, &str)] = &[
    ("string", "文字"),
    ("integer", "整数"),
    ("number", "数値"),
    ("boolean", "はい/いいえ"),
    ("user", "ユーザー"),
    ("channel", "チャンネル"),
    ("role", "ロール"),
    ("mentionable", "ユーザー/ロール"),
    ("attachment", "ファイル"),
    ("flags", "オプション"),
];

pub fn command_key(kind: String, name: String) -> String {
    format!(
        "{}{}",
        if kind.as_str() == "slash" {
            "/"
        } else {
            PREFIX
        },
        name
    )
}

pub fn permission_label(name: String) -> String {
    PERMISSION_LABELS
        .iter()
        .find(|(__k, _)| *__k == name.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or(name)
        .to_string()
}

pub fn _flag_names(permissions: Option<__XlatePermissions>) -> Vec<String> {
    if permissions.is_none() {
        return Vec::<String>::new();
    }
    permissions
        .clone()
        .unwrap()
        .into_iter()
        .filter_map(|__comp_item| {
            let (name, value) = __comp_item.clone();
            if value {
                Some(name)
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: function `_check_info` has unannotated parameter(s): check (core/help/help/command_catalog.py:99:0)

pub fn _merge_unique(lists: Vec<Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::<String>::new();
    for items in lists {
        for item in {
            let __v = ({
                let __v = (items).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::Array(vec![])
                }
            });
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            if !out.contains(&(__str_of(&(item)))) {
                out.push(__str_of(&(item.clone())));
            }
        }
    }
    out
}

pub fn _slash_root(command: Command) -> Command {
    let mut root = command;
    while getattr(root, "parent", ()).is_some() {
        root = root.parent;
    }
    root
}

pub fn _clean_description(mut text: Option<String>) -> String {
    text = Some(
        {
            let __v = (text).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "".to_string()
            }
        }
        .trim()
        .to_string(),
    );
    if ("…".to_string(), "...".to_string()).contains(&text.clone().unwrap()) {
        "".to_string()
    } else {
        text.clone().unwrap()
    }
}

// UNIMPLEMENTED: function `_slash_option` has unannotated parameter(s): parameter (core/help/help/command_catalog.py:138:0)

pub fn _slash_usage(name: String, options: Vec<Value>) -> String {
    let mut parts = vec![format!("/{}", name)];
    for option in options {
        let mut label = format!(
            "{}:<{}>",
            __str_of(
                &(option)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()
            ),
            TYPE_LABELS
                .iter()
                .find(|(__k, _)| *__k
                    == (option)
                        .get("type")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "type")))
                        .clone())
                .map(|(_, __v)| *__v)
                .unwrap_or(
                    (option)
                        .get("type")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "type")))
                        .clone()
                )
        );
        parts.push(
            if __truthy(
                &((option)
                    .get("required")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "required")))
                    .clone()),
            ) {
                label
            } else {
                format!("[{}]", label)
            },
        );
    }
    parts.join(" ")
}

pub fn _slash_entry(command: Command) -> Value {
    let mut root = _slash_root(command);
    let mut permissions: Vec<String> = _flag_names(root.default_permissions);
    let mut guild_only = getattr(root, "guild_only", false);
    let mut contexts = getattr(root, "allowed_contexts", ());
    if contexts.is_some() && contexts.guild && !(contexts.dm_channel || contexts.private_channel) {
        guild_only = true;
    }
    let mut node = command;
    while node.is_some() {
        for check in getattr(node, "checks", vec![]) {
            let (mut perms, mut only) = _check_info(check);
            permissions = _merge_unique(vec![
                serde_json::to_value(&(permissions)).unwrap(),
                serde_json::to_value(&(perms)).unwrap(),
            ]);
            guild_only = guild_only || only;
        }
        node = getattr(node, "parent", ());
    }
    let mut options = command
        .parameters
        .into_iter()
        .map(|p| _slash_option(p))
        .collect::<Vec<_>>();
    serde_json::Value::Object(
        vec![
            (
                ("name").to_string(),
                serde_json::to_value(&(command.qualified_name)).unwrap(),
            ),
            (
                ("kind").to_string(),
                serde_json::to_value(&("slash")).unwrap(),
            ),
            (
                ("summary").to_string(),
                serde_json::to_value(&(_clean_description(command.description))).unwrap(),
            ),
            (
                ("usage").to_string(),
                serde_json::to_value(&(_slash_usage(command.qualified_name, options))).unwrap(),
            ),
            (
                ("options").to_string(),
                serde_json::to_value(&(options)).unwrap(),
            ),
            (
                ("permissions").to_string(),
                serde_json::to_value(&(permissions)).unwrap(),
            ),
            (
                ("guild_only").to_string(),
                serde_json::to_value(&(guild_only)).unwrap(),
            ),
            (
                ("aliases").to_string(),
                serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
            ),
            (
                ("hidden").to_string(),
                serde_json::to_value(&(false)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: function `_annotation_type` has unannotated parameter(s): annotation (core/help/help/command_catalog.py:195:0)

pub fn _prefix_summary(command: Command) -> String {
    for text in (command.brief, command.short_doc, command.description) {
        text = text || !("").is_empty().strip();
        if text {
            return text.splitlines()[0 as usize];
        }
    }
    "".to_string()
}

pub fn _prefix_entry(command: Command) -> Value {
    let mut permissions: Vec<String> = Vec::<String>::new();
    let mut guild_only = false;
    let mut node = command;
    while node.is_some() {
        for check in node.checks {
            let (mut perms, mut only) = _check_info(check);
            permissions = _merge_unique(vec![
                serde_json::to_value(&(permissions)).unwrap(),
                serde_json::to_value(&(perms)).unwrap(),
            ]);
            guild_only = guild_only || only;
        }
        node = node.parent;
    }
    let mut options: Vec<Value> = Vec::new();
    for (name, parameter) in command.clean_params.iter() {
        options.push(serde_json::Value::Object(
            vec![
                (("name").to_string(), serde_json::to_value(&(name)).unwrap()),
                (
                    ("type").to_string(),
                    serde_json::to_value(&(_annotation_type(parameter.annotation))).unwrap(),
                ),
                (
                    ("required").to_string(),
                    serde_json::to_value(&(parameter.required)).unwrap(),
                ),
                (
                    ("description").to_string(),
                    serde_json::to_value(&(parameter.description || !("").is_empty().strip()))
                        .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    let mut signature = command.signature;
    let mut usage = format!(
        "{}{}",
        format!("{}{}", PREFIX, command.qualified_name),
        if signature {
            format!(" {}", signature)
        } else {
            "".to_string()
        }
    );
    serde_json::Value::Object(
        vec![
            (
                ("name").to_string(),
                serde_json::to_value(&(command.qualified_name)).unwrap(),
            ),
            (
                ("kind").to_string(),
                serde_json::to_value(&("prefix")).unwrap(),
            ),
            (
                ("summary").to_string(),
                serde_json::to_value(&(_prefix_summary(command))).unwrap(),
            ),
            (
                ("usage").to_string(),
                serde_json::to_value(&(usage)).unwrap(),
            ),
            (
                ("options").to_string(),
                serde_json::to_value(&(options)).unwrap(),
            ),
            (
                ("permissions").to_string(),
                serde_json::to_value(&(permissions)).unwrap(),
            ),
            (
                ("guild_only").to_string(),
                serde_json::to_value(&(guild_only)).unwrap(),
            ),
            (
                ("aliases").to_string(),
                serde_json::to_value(&(command.aliases.into_iter().collect::<Vec<_>>())).unwrap(),
            ),
            (
                ("hidden").to_string(),
                serde_json::to_value(&(true)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn registered_commands(bot: __XlateBot) -> Value {
    let mut found: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for command in todo!("UNIMPLEMENTED: discord transport method .walk_commands() is unsupported")
    {
        if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
            found[command_key("slash".to_string(), command.qualified_name)] =
                serde_json::to_value(&(command)).unwrap();
        }
    }
    for command in todo!("UNIMPLEMENTED: discord transport method .walk_commands() is unsupported")
    {
        found[command_key("prefix".to_string(), command.qualified_name)] =
            serde_json::to_value(&(command)).unwrap();
    }
    found
}

pub fn _apply_meta(mut entry: &Value, meta: &Value) -> Value {
    for field in {
        let __t = (("summary".to_string(), "usage".to_string()));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        if __truthy(&(__get(&meta, &field))) {
            entry[field] = serde_json::to_value(
                &((meta)
                    .get(field.as_str())
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", field.as_str())))
                    .clone()),
            )
            .unwrap();
        }
    }
    let mut option_notes = {
        let __v = (__get(&meta, "options")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    for option in {
        let __v = ((entry)
            .get("options")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "options")))
            .clone());
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        if __truthy(
            &({
                let __v = (!(__truthy(
                    &((option)
                        .get("description")
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", "description"))
                        })
                        .clone()),
                )))
                .clone();
                if __v {
                    (__get(
                        &option_notes,
                        (option)
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone(),
                    ))
                    .clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            option["description"] = serde_json::to_value(
                &((option_notes)
                    .get(
                        ((option)
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (option)
                                    .get("name")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "name")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone()),
            )
            .unwrap();
        }
    }
    entry["permissions"] = serde_json::to_value(
        &(_merge_unique(vec![
            (entry)
                .get("permissions")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "permissions")))
                .clone(),
            (__get(&meta, "permissions")).clone(),
        ])),
    )
    .unwrap();
    if __truthy(&(__get(&meta, "guild_only"))) {
        entry["guild_only"] = serde_json::to_value(&(true)).unwrap();
    }
    entry["hidden"] = serde_json::to_value(
        &(__truthy(
            &(__get_or(
                &meta,
                "hidden",
                (entry)
                    .get("hidden")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                    .clone(),
            )),
        )),
    )
    .unwrap();
    entry["category"] = serde_json::to_value(&(__get(&meta, "category"))).unwrap();
    entry["guide"] =
        serde_json::to_value(&(crate::core::help::help::command_meta::resolve_guide(meta)))
            .unwrap();
    (entry).clone()
}

pub fn build_catalog(
    bot: __XlateBot,
    mut meta: Option<Value>,
    mut categories: Option<Vec<Value>>,
    now: Option<__XlateDatetime>,
) -> Value {
    meta = if meta.is_none() {
        crate::core::help::help::command_meta::__data_COMMAND_META()
    } else {
        meta.clone().unwrap()
    };
    categories = if categories.is_none() {
        crate::core::help::help::command_meta::__data_CATEGORIES()
    } else {
        categories.clone().unwrap()
    }
    .into_iter()
    .map(|c| dict(c))
    .collect::<Vec<_>>();
    let mut category_ids = categories.into_iter().map(|c| c["id"]).collect::<Vec<_>>();
    let mut entries = vec![];
    for (key, command) in registered_commands(bot).as_object().unwrap().iter() {
        let mut entry = if key.starts_with(&"/") {
            _slash_entry(command)
        } else {
            _prefix_entry(command)
        };
        entry = _apply_meta(
            &(entry),
            &(match &(meta) {
                Some(__xlate_dict) => __get_or(
                    &__xlate_dict,
                    key,
                    serde_json::Value::Object(vec![].into_iter().collect()),
                ),
                None => __xlate_raise(
                    "AttributeError",
                    "'NoneType' object has no attribute 'get'".to_string(),
                ),
            }),
        );
        if !category_ids.contains(
            &(entry)
                .get("category")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "category")))
                .clone(),
        ) {
            entry["category"] = serde_json::to_value(
                &((__data_OTHER_CATEGORY())
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            )
            .unwrap();
        }
        entries.push(entry.clone());
    }
    if entries.iter().any(|e| {
        (*e)["category"]
            == (__data_OTHER_CATEGORY())
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()
    }) && !category_ids.contains(
        &(__data_OTHER_CATEGORY())
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone(),
    ) {
        categories.push(
            serde_json::to_value(&(__data_OTHER_CATEGORY())).unwrap_or(serde_json::Value::Null),
        );
        category_ids.push(
            (__data_OTHER_CATEGORY())
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone(),
        );
    }
    let mut order = category_ids
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|__comp_item| {
            let (index, cid) = __comp_item.clone();
            Some((cid, index))
        })
        .collect::<std::collections::HashMap<_, _>>();
    entries.sort_by_cached_key(|e| {
        (
            order[(*e)["category"]],
            (*e)["name"],
            KINDS.index((*e)["kind"]),
        )
    });
    for category in categories {
        category.setdefault("guide", ());
        // UNIMPLEMENTED: assignment target is unsupported (core/help/help/command_catalog.py:314:8)
    }
    let mut ordered = entries
        .iter()
        .map(|e| {
            serde_json::Value::Object(
                {
                    let __t = (COMMAND_FIELDS);
                    vec![
                        __t.0.clone(),
                        __t.1.clone(),
                        __t.2.clone(),
                        __t.3.clone(),
                        __t.4.clone(),
                        __t.5.clone(),
                        __t.6.clone(),
                        __t.7.clone(),
                        __t.8.clone(),
                        __t.9.clone(),
                        __t.10.clone(),
                    ]
                    .into_iter()
                }
                .map(|field| (field, serde_json::to_value(&((*e)[field])).unwrap()))
                .collect::<serde_json::Map<_, _>>(),
            )
        })
        .collect::<Vec<_>>();
    serde_json::Value::Object(
        vec![
            (
                ("generated_at").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (now).clone();
                        if (__v).as_ref().is_some_and(|__x| true) {
                            __v.unwrap()
                        } else {
                            __XlateDatetime::now(Some(__XlateTimezone::utc()))
                        }
                    }
                    .isoformat_sep_timespec("T", "seconds")),
                )
                .unwrap(),
            ),
            (
                ("categories").to_string(),
                serde_json::to_value(
                    &(categories
                        .into_iter()
                        .map(|c| {
                            serde_json::Value::Object(
                                {
                                    let __t = (CATEGORY_FIELDS);
                                    vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()]
                                        .into_iter()
                                }
                                .map(|field| {
                                    (field, serde_json::to_value(&(c.get(field))).unwrap())
                                })
                                .collect::<serde_json::Map<_, _>>(),
                            )
                        })
                        .collect::<Vec<_>>()),
                )
                .unwrap(),
            ),
            (
                ("commands").to_string(),
                serde_json::to_value(&(ordered)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub const CATEGORY_FIELDS: (&str, &str, &str, &str) = ("id", "label", "description", "guide");

pub const COMMAND_FIELDS: (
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
    "name",
    "kind",
    "category",
    "summary",
    "usage",
    "options",
    "permissions",
    "guild_only",
    "aliases",
    "hidden",
    "guide",
);

pub const OPTION_FIELDS: (&str, &str, &str, &str) = ("name", "type", "required", "description");

pub fn visible_commands(catalog: &Value, category: Option<String>) -> Vec<Value> {
    {
        let __v = ((catalog)
            .get("commands")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "commands")))
            .clone());
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .filter(|c| {
        !(__truthy(
            &((c)
                .get("hidden")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                .clone()),
        )) && (category.is_none()
            || (c)
                .get("category")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "category")))
                .clone()
                .as_str()
                == Some(category.clone().unwrap().as_str()))
    })
    .map(|c| c)
    .collect::<Vec<_>>()
}

pub fn find_command(catalog: &Value, mut query: String, include_hidden: bool) -> Option<Value> {
    query = {
        let __v = (query).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .split_whitespace()
    .map(|__s| __s.to_string())
    .collect::<Vec<String>>()
    .join(" ");
    if !(!(query).is_empty()) {
        return { None };
    }
    let mut pool = if include_hidden {
        (catalog)
            .get("commands")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "commands")))
            .clone()
    } else {
        serde_json::to_value(&(visible_commands(catalog, { None }))).unwrap()
    };
    for command in {
        let __v = (pool);
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        if command_key(
            __str_of(
                &((command)
                    .get("kind")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
                    .clone()),
            ),
            __str_of(
                &((command)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()),
            ),
        ) == query
        {
            return Some(command);
        }
    }
    let mut bare = {
        let __chars = "/!";
        query
            .trim_start_matches(|__c: char| __chars.contains(__c))
            .to_string()
    }
    .trim()
    .to_string();
    let mut kinds: Value = serde_json::Value::Null;
    if query.starts_with(&"/") {
        kinds = serde_json::to_value(&(("slash".to_string(),))).unwrap();
    } else if query.starts_with(&"!") {
        kinds = serde_json::to_value(&(("prefix".to_string(),))).unwrap();
    } else {
        kinds = serde_json::to_value(&(KINDS)).unwrap();
    }
    let mut matches = {
        let __v = (pool);
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .filter(|c| {
        (c).get("name")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
            .clone()
            .as_str()
            == Some(bare.as_str())
            && kinds
                .get(
                    &(c).get("kind")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
                        .clone(),
                )
                .is_some()
    })
    .map(|c| c)
    .collect::<Vec<_>>();
    matches.sort_by_cached_key(|c| {
        KINDS.index(
            (*c).get("kind")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
                .clone(),
        )
    });
    if !(matches).is_empty() {
        Some(__xlate_index(&matches, 0 as i64))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn validate_catalog(catalog: &Value) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    // UNIMPLEMENTED: function `expect` has unannotated parameter(s): condition, message (core/help/help/command_catalog.py:361:4)
    expect(
        {
            let __v = (catalog);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .cloned()
        .collect::<std::collections::HashSet<_>>()
            == std::collections::HashSet::from([
                "generated_at".to_string(),
                "categories".to_string(),
                "commands".to_string(),
            ]),
        format!("最上位のキーが違います: {}", {
            let mut __v = catalog.clone();
            __v.sort();
            if false {
                __v.reverse();
            }
            __v
        }),
    );
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<String>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                __XlateDatetime::fromisoformat(&__get_str(&catalog, "generated_at", ""));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<String>> {
                                problems
                                    .push(("generated_at が ISO 8601 ではありません").to_string());
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    let mut ids = vec![];
    for category in {
        let __v = (__get_or(&catalog, "categories", serde_json::Value::Array(vec![])));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        expect(
            {
                let __v = (category);
                let mut __items: Vec<Value> = Vec::new();
                if let Some(__o) = __v.as_object() {
                    __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                } else if let Some(__a) = __v.as_array() {
                    __items = __a.clone();
                } else if let Some(__s) = __v.as_str() {
                    __items = __s
                        .chars()
                        .map(|__c| Value::String(__c.to_string()))
                        .collect();
                }
                __items.into_iter()
            }
            .cloned()
            .collect::<std::collections::HashSet<_>>()
                == {
                    let __t = (CATEGORY_FIELDS);
                    vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
                }
                .copied()
                .collect::<std::collections::HashSet<_>>(),
            format!("カテゴリのキーが違います: {}", __str_of(&category)),
        );
        expect(
            {
                let __v = ({
                    let __v = &(__get(&category, "id"));
                    (__v.is_string())
                })
                .clone();
                if __v {
                    (__get(&category, "id")).clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            },
            format!("カテゴリ id が空です: {}", __str_of(&category)),
        );
        expect(
            {
                let __v = ({
                    let __v = &(__get(&category, "label"));
                    (__v.is_string())
                })
                .clone();
                if __v {
                    (__get(&category, "label")).clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            },
            format!("label が空です: {}", __str_of(&__get(&category, "id"))),
        );
        expect(
            ({
                let __v = &(__get(&category, "description"));
                (__v.is_string())
            }),
            format!(
                "description が文字ではありません: {}",
                __str_of(&__get(&category, "id"))
            ),
        );
        expect(
            __get(&category, "guide").is_none()
                || ({
                    let __v = &(__get(&category, "guide"));
                    (__v.is_string())
                }),
            format!("guide の型: {}", __str_of(&__get(&category, "id"))),
        );
        ids.push(__get(&category, "id"));
    }
    expect(
        ((ids).len() as i64)
            == ((ids
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>())
            .len() as i64),
        format!("カテゴリ id が重複しています: {}", ids),
    );
    let mut seen = std::collections::HashSet::new();
    for command in {
        let __v = (__get_or(&catalog, "commands", serde_json::Value::Array(vec![])));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        let mut label = format!(
            "{}:{}",
            __str_of(&__get(&command, "kind")),
            __str_of(&__get(&command, "name"))
        );
        expect(
            {
                let __v = (command);
                let mut __items: Vec<Value> = Vec::new();
                if let Some(__o) = __v.as_object() {
                    __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                } else if let Some(__a) = __v.as_array() {
                    __items = __a.clone();
                } else if let Some(__s) = __v.as_str() {
                    __items = __s
                        .chars()
                        .map(|__c| Value::String(__c.to_string()))
                        .collect();
                }
                __items.into_iter()
            }
            .cloned()
            .collect::<std::collections::HashSet<_>>()
                == {
                    let __t = (COMMAND_FIELDS);
                    vec![
                        __t.0.clone(),
                        __t.1.clone(),
                        __t.2.clone(),
                        __t.3.clone(),
                        __t.4.clone(),
                        __t.5.clone(),
                        __t.6.clone(),
                        __t.7.clone(),
                        __t.8.clone(),
                        __t.9.clone(),
                        __t.10.clone(),
                    ]
                    .into_iter()
                }
                .copied()
                .collect::<std::collections::HashSet<_>>(),
            format!("{}: キーが違います: {}", label, {
                let mut __v = command.clone();
                __v.sort();
                if false {
                    __v.reverse();
                }
                __v
            }),
        );
        expect(
            KINDS.contains(&__get(&command, "kind")),
            format!("{}: kind が不正です", label),
        );
        expect(
            {
                let __v = ({
                    let __v = &(__get(&command, "name"));
                    (__v.is_string())
                })
                .clone();
                if __v {
                    (__get(&command, "name")).clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            },
            format!("{}: name が空です", label),
        );
        expect(
            ids.contains(&(__get(&command, "category"))),
            format!(
                "{}: category {} がありません",
                label,
                format!("{:?}", __get(&command, "category"))
            ),
        );
        for field in {
            let __t = (("summary".to_string(), "usage".to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            expect(
                ({
                    let __v = &(__get(&command, &field));
                    (__v.is_string())
                }),
                format!("{}: {} が文字ではありません", label, field),
            );
        }
        for field in {
            let __t = (("guild_only".to_string(), "hidden".to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            expect(
                ({
                    let __v = &(__get(&command, &field));
                    (__v.is_boolean())
                }),
                format!("{}: {} が真偽値ではありません", label, field),
            );
        }
        for field in {
            let __t = (("permissions".to_string(), "aliases".to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            expect(
                ({
                    let __v = &(__get(&command, &field));
                    (__v.is_array())
                }) && {
                    let __v = (__get_or(&command, &field, serde_json::Value::Array(vec![])));
                    let mut __items: Vec<Value> = Vec::new();
                    if let Some(__o) = __v.as_object() {
                        __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                    } else if let Some(__a) = __v.as_array() {
                        __items = __a.clone();
                    } else if let Some(__s) = __v.as_str() {
                        __items = __s
                            .chars()
                            .map(|__c| Value::String(__c.to_string()))
                            .collect();
                    }
                    __items.into_iter()
                }
                .all(|x| {
                    ({
                        let __v = &(*x);
                        (__v.is_string())
                    })
                }),
                format!("{}: {} が文字のリストではありません", label, field),
            );
        }
        expect(
            __get(&command, "guide").is_none()
                || ({
                    let __v = &(__get(&command, "guide"));
                    (__v.is_string())
                }),
            format!("{}: guide の型", label),
        );
        for option in {
            let __v = (if ({
                let __v = &(__get(&command, "options"));
                (__v.is_array())
            }) {
                __get_or(&command, "options", serde_json::Value::Array(vec![]))
            } else {
                serde_json::to_value(&(vec![()])).unwrap()
            });
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            let mut ok = (option.is_object())
                && {
                    let __v = (option);
                    let mut __items: Vec<Value> = Vec::new();
                    if let Some(__o) = __v.as_object() {
                        __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                    } else if let Some(__a) = __v.as_array() {
                        __items = __a.clone();
                    } else if let Some(__s) = __v.as_str() {
                        __items = __s
                            .chars()
                            .map(|__c| Value::String(__c.to_string()))
                            .collect();
                    }
                    __items.into_iter()
                }
                .cloned()
                .collect::<std::collections::HashSet<_>>()
                    == {
                        let __t = (OPTION_FIELDS);
                        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
                    }
                    .copied()
                    .collect::<std::collections::HashSet<_>>()
                && ({
                    let __v = &((option)
                        .get("name")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                        .clone());
                    (__v.is_string())
                })
                && ({
                    let __v = &((option)
                        .get("type")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "type")))
                        .clone());
                    (__v.is_string())
                })
                && ({
                    let __v = &((option)
                        .get("required")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "required")))
                        .clone());
                    (__v.is_boolean())
                })
                && ({
                    let __v = &((option)
                        .get("description")
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", "description"))
                        })
                        .clone());
                    (__v.is_string())
                });
            expect(
                ok,
                format!("{}: options の形式が違います: {}", label, __str_of(&option)),
            );
        }
        expect(
            !seen.contains(&(__get(&command, "kind"), __get(&command, "name"))),
            format!("{}: 重複しています", label),
        );
        {
            seen.insert(
                serde_json::to_value(&((__get(&command, "kind"), __get(&command, "name"))))
                    .unwrap(),
            );
        };
    }
    problems
}

fn main() {}
