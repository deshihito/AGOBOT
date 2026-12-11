//! Git publishing backends for the push_changes / create_pull_request tools.
//!
//! The agent holds PR authority (user decision 2026-11-30: a harness with
//! strong restrictions is one nobody uses). HOW the authority is exercised
//! depends on the deployment:
//!
//! - CLI: LocalGitBackend — the user's own git/gh credentials on their
//!   machine, exactly like the user running the commands themselves.
//! - Web: GatewayGitBackend — the worker asks the Web app server, which
//!   holds the user's GitHub OAuth token and performs the push / PR call.
//!   The token never enters the worker process or the model's environment.
//!
//! Both return result strings for the model ("OK: ..." / "ERROR: ...").

use std::path::PathBuf;

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import subprocess (mapped)

// UNIMPLEMENTED: import `urllib.error` has no Rust mapping (code-harness/harness/gitpub.py:20:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/gitpub.py:21:0)

// import pathlib (mapped)

pub const GIT_IDENTITY: &[&str] = &[
    "-c",
    "user.email=harness@agobot.app",
    "-c",
    "user.name=AGO CODE HARNESS",
];

pub const DEFAULT_MESSAGE: &str = "AGO CODE HARNESS changes";

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (code-harness/harness/gitpub.py:29:0)

pub fn _is_repo(d: &PathBuf) -> bool {
    let (mut code, _) = _git(d, "rev-parse", "--git-dir");
    code == 0
}

// UNIMPLEMENTED: function _resolve_repo: return type annotation has no Rust equivalent in v1 (code-harness/harness/gitpub.py:45:0)

pub fn _current_branch(d: &PathBuf) -> String {
    let (mut code, mut out) = _git(d, "branch", "--show-current");
    if code == 0 {
        out.strip()
    } else {
        ""
    }
}

pub struct LocalGitBackend {}
impl LocalGitBackend {
    pub fn push(&self, root: &PathBuf, message: Option<String>, repo: Option<String>) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if d.is_string() {
            return d;
        }
        let mut branch = _current_branch(d);
        if !(!(branch).is_empty()) {
            return "ERROR: not on a branch (detached HEAD); nothing to push".to_string();
        }
        let (mut code, mut status) = _git(d, "status", "--porcelain");
        let mut dirty = status
            .splitlines()
            .into_iter()
            .filter(|ln| ln.strip() && !ln.contains(&".ago-harness"))
            .map(|ln| ln)
            .collect::<Vec<_>>();
        let mut committed = "";
        if dirty {
            _git(d, "add", "-A", "--", ".", ":(exclude).ago-harness");
            let (mut code, mut out) = _git(
                d,
                todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
                "commit",
                "-q",
                "-m",
                {
                    let __v = (message).clone();
                    if __v.is_some() {
                        __v
                    } else {
                        DEFAULT_MESSAGE
                    }
                },
            );
            if code != 0 {
                return format!("ERROR: commit failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
            }
            committed = " (committed pending changes first)";
        }
        let (mut code, mut out) = _git(d, "push", "origin", format!("HEAD:refs/heads/{}", branch));
        if code != 0 {
            return format!("ERROR: push failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
        format!("OK: pushed branch {} to origin{}", branch, committed)
    }
    pub fn pull_request(
        &self,
        root: &PathBuf,
        title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if d.is_string() {
            return d;
        }
        let mut pushed = self.push(root);
        if pushed.startswith("ERROR") {
            return pushed;
        }
        let mut branch = _current_branch(d);
        if !((title).is_some()) {
            let (_, mut subject) = _git(d, "log", "-1", "--pretty=%s");
            title = subject.strip() || !(DEFAULT_MESSAGE).is_empty();
        }
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (proc) escape into enclosing scope (code-harness/harness/gitpub.py:116:8)
        let mut out = proc.stdout + proc.stderr.strip();
        if proc.returncode != 0 {
            return format!("ERROR: gh pr create failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
        let mut url = out
            .splitlines()
            .into_iter()
            .filter(|ln| ln.strip().startswith("http"))
            .map(|ln| ln.strip())
            .into_iter()
            .next()
            .unwrap_or("");
        format!("OK: pull request created: {}", url || todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))
    }
}

// UNIMPLEMENTED: class GatewayGitBackend: field `base_url` has no usable type annotation (from the __init__ parameter) (code-harness/harness/gitpub.py:134:0)

fn main() {}
