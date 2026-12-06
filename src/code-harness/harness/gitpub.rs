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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:15:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:19:0)

// UNIMPLEMENTED: import urllib.error (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:20:0)

// UNIMPLEMENTED: import urllib.request (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:21:0)

const GIT_IDENTITY: &[&str] = &[
    "-c",
    "user.email=harness@agobot.app",
    "-c",
    "user.name=AGO CODE HARNESS",
];

const DEFAULT_MESSAGE: &str = "AGO CODE HARNESS changes";

// UNIMPLEMENTED: function _git: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:29:0)

fn _is_repo(d: Path) -> bool {
    (code, _) = _git(d, "rev-parse", "--git-dir");
    code == 0
}

// UNIMPLEMENTED: function _resolve_repo: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:45:0)

fn _current_branch(d: Path) -> String {
    (code, out) = _git(d, "branch", "--show-current");
    if code == 0 {
        out.strip()
    } else {
        "".to_string()
    }
}

struct LocalGitBackend {}

impl LocalGitBackend {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:78:4)

    fn push(&self, root: Path, message: Option<String>, repo: Option<String>) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if isinstance(d, str) {
            return d;
        }
        let mut branch = _current_branch(d);
        if branch.is_empty() {
            return "ERROR: not on a branch (detached HEAD); nothing to push".to_string();
        }
        (code, status) = _git(d, "status", "--porcelain");
        let mut dirty = status
            .splitlines()
            .iter()
            .filter(|ln| **ln.strip() && !**ln.contains(&".ago-harness"))
            .map(|ln| *ln)
            .collect();
        let mut committed = "";
        if dirty {
            _git(d, "add", "-A", "--", ".", ":(exclude).ago-harness");
            (code, out) = _git(
                d,
                GIT_IDENTITY,
                "commit",
                "-q",
                "-m",
                message || DEFAULT_MESSAGE,
            );
            if code != 0 {
                return format!("ERROR: commit failed: {}", out[unimplemented!()]);
            }
            committed = " (committed pending changes first)";
        }
        (code, out) = _git(d, "push", "origin", format!("HEAD:refs/heads/{}", branch));
        if code != 0 {
            return format!("ERROR: push failed: {}", out[unimplemented!()]);
        }
        format!("OK: pushed branch {} to origin{}", branch, committed)
    }

    fn pull_request(
        &self,
        root: Path,
        title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if isinstance(d, str) {
            return d;
        }
        let mut pushed = self.push(root);
        if pushed.startswith("ERROR") {
            return pushed;
        }
        let mut branch = _current_branch(d);
        if !title {
            (_, subject) = _git(d, "log", "-1", "--pretty=%s");
            title = Some(subject.strip() || DEFAULT_MESSAGE);
        }
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:116:8)
        let mut proc = subprocess::run(vec![
            "gh",
            "pr",
            "create",
            "--title",
            title,
            "--body",
            body || "— AGO CODE HARNESS",
            "--head",
            branch,
        ]);
        let mut out = proc.stdout + proc.stderr.strip();
        if proc.returncode != 0 {
            return format!("ERROR: gh pr create failed: {}", out[unimplemented!()]);
        }
        let mut url = next(
            out.splitlines()
                .iter()
                .filter(|ln| **ln.strip().startswith("http"))
                .map(|ln| *ln.strip())
                .collect(),
            "",
        );
        format!("OK: pull request created: {}", url || out[unimplemented!()])
    }
}

// UNIMPLEMENTED: class GatewayGitBackend: field `base_url` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/gitpub.py:134:0)

fn main() {}
