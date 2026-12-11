use std::collections::HashSet;

fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}

// import asyncio (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `pty` has no Rust mapping (core/support/terminal/cog.py:3:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/terminal/cog.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/terminal/cog.py:5:0)

pub fn __data_ALLOWED_USER_IDS() -> &'static HashSet<i64> {
    static DATA: std::sync::OnceLock<HashSet<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from([1320705325686587408, 1000302102473613373]))
}

// UNIMPLEMENTED: function `run_interactive_terminal` has unannotated parameter(s): bot, thread, cmd, is_normal_mode (core/support/terminal/cog.py:13:0)

// UNIMPLEMENTED: class TerminalModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/terminal/cog.py:110:0)

// UNIMPLEMENTED: class TerminalView: inheritance from discord.ui.View is not supported in v1 (core/support/terminal/cog.py:143:0)

// UNIMPLEMENTED: class TerminalCog: inheritance from commands.Cog is not supported in v1 (core/support/terminal/cog.py:161:0)

// UNIMPLEMENTED: function `guild_list_messages` has unannotated parameter(s): guilds (core/support/terminal/cog.py:191:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/terminal/cog.py:206:0)

pub fn main() {
    let mut TARGET_DIR = __xlate_expanduser(&"~/BOT");
}
