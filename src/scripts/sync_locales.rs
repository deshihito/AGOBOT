//! Fill missing locale keys using a local LibreTranslate instance.
//!
//! Usage:
//!   python scripts/sync_locales.py --targets en,zh,ko,id,th,ar,hi

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:7:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:9:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:10:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:14:0)

// UNIMPLEMENTED: import core.general.libretranslate (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:22:0)

fn protect(text: String) -> (String, HashMap<String, String>) {
    let mut tokens: HashMap<String, String> = HashMap::new();
    // UNIMPLEMENTED: function replace: parameter `match` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:29:4)
    (TOKEN_RE.sub(replace, text), tokens)
}

fn restore(text: String, tokens: HashMap<String, String>) -> String {
    for (placeholder, original) in tokens.iter() {
        text = text.replace(placeholder, original);
    }
    text
}

fn load_json(path: Path) -> HashMap<String, String> {
    if !path.exists() {
        return HashMap::new();
    }
    let mut data = serde_json::from_str::<serde_json::Value>(&path.read_text()).unwrap();
    if !data.is_object() {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:47:8)
        panic!("raise");
    }
    unimplemented!()
}

fn save_json(path: Path, data: HashMap<String, String>) {
    path.parent.mkdir();
    let mut temporary = path.with_suffix(format!("{}{}", path.suffix, ".tmp"));
    temporary.write_text(serde_json::to_string(&dict(sorted(data.iter()))).unwrap() + "\n");
    temporary.replace(path);
}

// UNIMPLEMENTED: function git: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:79:0)

fn commit_and_push(paths: Vec<Path>, message: String, push: bool, remote: String) {
    if paths.is_empty() {
        println!("{}", "No locale files changed; nothing to commit");
        return;
    }
    if git("diff", "--cached", "--quiet").returncode != 0 {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:88:8)
        panic!("raise");
    }
    let mut relative_paths: Vec<String> = vec![];
    for path in paths {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:91:8)
        relative_paths.push((path.resolve().relative_to(ROOT.resolve()).to_string()));
    }
    git("add", "--", relative_paths);
    if git("diff", "--cached", "--quiet").returncode == 0 {
        println!("{}", "No locale changes detected; nothing to commit");
        return;
    }
    git("commit", "-m", message);
    println!("Committed {}", relative_paths.join(", "));
    if push {
        let mut branch = git("branch", "--show-current").stdout.strip();
        if !branch {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:104:12)
            panic!("raise");
        }
        git("push", remote, branch);
        println!("Pushed {}/{}", remote, branch);
    }
}

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut TOKEN_RE = re::compile("\\{[^{}]+\\}|`[^`]+`|https?://[^\\s)]+");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:58:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:109:0)
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/scripts/sync_locales.py:166:4)
    panic!("raise");
}
