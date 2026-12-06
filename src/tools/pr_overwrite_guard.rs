//! PR overwrite guard: detect a PR silently cancelling other work.
//!
//! Failure mode this guards against (observed 2026-11-15, PR #881 vs #879):
//! a branch is committed from a stale whole-file snapshot. The resulting
//! commit *deletes* lines that another PR added minutes earlier, as if the
//! deletion were intentional, so git merges it cleanly and the earlier
//! PR's work disappears from main without any conflict.
//!
//! This script compares the PR head against the merge-base and looks at
//! the substantive lines the PR deletes. A deleted line is "protected"
//! when `git blame` on the merge-base attributes it to a recent commit.
//! Two rules flag a file:
//!
//!   R1 (foreign work): >= FOREIGN_MIN deleted protected lines in one
//!      file whose blame author is not one of the PR's commit authors,
//!      added within FOREIGN_DAYS days.
//!   R2 (bulk rewrite): >= BULK_MIN deleted protected lines in one file
//!      added within BULK_DAYS days, regardless of author. Whole-file
//!      rewrites of hot files are exactly how cancellations happen.
//!
//! Legitimate removals override the guard by adding the PR label
//! `confirm-removals` (the workflow passes --soft then); the report is
//! printed either way so the deletions stay visible in the CI log and in
//! the job summary.
//!
//! Lines that still exist elsewhere in the PR's version of the same file
//! (moved code) are not counted. Whole-file deletions are not counted
//! (they are obvious in the PR file list). Trivial lines (short or pure
//! punctuation) are not counted. Generated/lock files are exempt.
//!
//! Usage:
//!   pr_overwrite_guard.py --base <sha> --head <sha> [--soft]
//! Exit code 0 = pass, 1 = flagged (unless --soft), 2 = usage/git error.

use std::collections::HashMap;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:37:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:39:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:41:0)

const FOREIGN_DAYS: i64 = 30;

const FOREIGN_MIN: i64 = 3;

const BULK_DAYS: i64 = 7;

const BULK_MIN: i64 = 20;

const MIN_LINE_LEN: i64 = 12;

// UNIMPLEMENTED: function git: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:62:0)

fn is_exempt(path: String) -> bool {
    EXEMPT_PATTERNS.iter().any(|p| *p.search(path))
}

fn parse_deleted_lines(diff_text: String) -> Vec<(i64, String)> {
    "Return (merge-base line number, content) for each deleted line.";
    let mut deleted: Vec<(i64, String)> = vec![];
    let mut base_lineno = ();
    for line in diff_text.splitlines() {
        if line.startswith("@@") {
            let mut m = regex::Regex::new("-(\\d+)(?:,(\\d+))?")
                .unwrap()
                .is_match(line);
            base_lineno = if m { (m.group(1) as i64) } else { () };
            continue;
        }
        if base_lineno == () {
            continue;
        }
        if line.startswith("-") && !line.startswith("---") {
            deleted.push((base_lineno, line[unimplemented!()]));
            base_lineno += 1;
        } else if line.startswith("+") && !line.startswith("+++") {
            continue;
        } else if line.startswith("\\") {
            continue;
        } else {
            base_lineno += 1;
        }
    }
    deleted
}

fn blame_map(rev: String, path: String) -> HashMap<i64, (String, String, i64)> {
    "Line number -> (commit sha, author ident, author time) at rev.";
    let mut out = git("blame", "--porcelain", rev, "--", path);
    let mut result: HashMap<i64, (String, String, i64)> = HashMap::new();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:105:4)
    let mut sha = "";
    let mut lineno = 0;
    for line in out.splitlines() {
        if regex::Regex::new("^[0-9a-f]{40} \\d+ \\d+")
            .unwrap()
            .is_match(line)
        {
            let mut parts = line.split();
            sha = parts[0];
            lineno = (parts[2] as i64);
            info_by_sha.setdefault(sha, vec!["", 0]);
        } else if line.startswith("author ") && !line.startswith("author-") {
            info_by_sha[(sha) as usize][0] = line[unimplemented!()];
        } else if line.startswith("author-mail ") {
            let mut mail = line[unimplemented!()];
            info_by_sha[(sha) as usize][0] = format!("{} {}", info_by_sha[(sha) as usize][0], mail)
                .trim()
                .to_string();
        } else if line.startswith("author-time ") {
            info_by_sha[(sha) as usize][1] = (line[unimplemented!()] as i64);
        } else if line.startswith("\t") {
            (author, author_time) = info_by_sha.get(sha, vec!["", 0]);
            result.insert(lineno, (sha, author.lower(), author_time));
        }
    }
    result
}

fn main() {
    let mut EXEMPT_PATTERNS = vec![
        re::compile("(^|/)package-lock\\.json$"),
        re::compile("\\.lock$"),
        re::compile("^web/data/.*\\.json$"),
        re::compile("^\\.github/"),
        re::compile("^tools/pr_overwrite_guard\\.py$"),
    ];
    let mut TRIVIAL = re::compile("^[\\s\\{\\}\\(\\)\\[\\];,<>/]+$");
    let mut ap = argparse::ArgumentParser();
    ap.add_argument("--base");
    ap.add_argument("--head");
    ap.add_argument("--soft");
    let mut args = ap.parse_args();
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:135:4)
    let mut merge_base = git("merge-base", args.base, args.head).trim().to_string();
    let mut head_time = (git("log", "-1", "--format=%ct", args.head)
        .trim()
        .to_string() as i64);
    let mut pr_authors = unimplemented!();
    let mut name_status = git("diff", "--name-status", merge_base, args.head).splitlines();
    let mut changed: Vec<String> = vec![];
    for entry in name_status {
        let mut parts = entry.split("\t");
        let mut status = parts[0];
        if status.startswith("D") || status.startswith("A") {
            continue;
        }
        let mut path = parts[(-1) as usize];
        if !is_exempt(path) {
            changed.push(path);
        }
    }
    let mut numstat = HashMap::new();
    for entry in git("diff", "--numstat", merge_base, args.head).splitlines() {
        parts = entry.split("\t");
        if (parts.len() as i64) == 3 {
            numstat[parts[2]] = (parts[0], parts[1]);
        }
    }
    let mut flagged: Vec<String> = vec![];
    let mut report: Vec<String> = vec![];
    for path in changed {
        if __get_or(&numstat, path, ("0", "0"))[0].as_str() == Some("-") {
            continue;
        }
        let mut diff_text = git(
            "diff",
            "--unified=0",
            "--no-color",
            merge_base,
            args.head,
            "--",
            path,
        );
        let mut deleted = parse_deleted_lines(diff_text);
        if deleted.is_empty() {
            continue;
        }
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:181:8)
        let mut head_content = git("show", format!("{}:{}", args.head, path));
        let mut head_lines = Counter(
            head_content
                .splitlines()
                .iter()
                .filter(|ln| **ln.strip())
                .map(|ln| *ln.strip())
                .collect(),
        );
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:188:8)
        let mut blame = blame_map(merge_base, path);
        let mut foreign: Vec<(i64, String, String)> = vec![];
        let mut recent = 0;
        let mut subjects: HashMap<String, String> = HashMap::new();
        for (lineno, content) in deleted {
            let mut stripped = content.trim().to_string();
            if (stripped.len() as i64) < MIN_LINE_LEN || TRIVIAL.r#match(stripped) {
                continue;
            }
            if head_lines
                .iter()
                .find(|(k, _)| *k == stripped)
                .map(|(_, v)| *v)
                .unwrap_or(0)
                > 0
            {
                head_lines[(stripped) as usize] -= 1;
                continue;
            }
            let mut info = blame.get(&lineno).cloned();
            if info == () {
                continue;
            }
            (sha, author, atime) = info;
            let mut age_days = if atime {
                head_time - atime / 86400
            } else {
                9999
            };
            let mut author_foreign = !pr_authors
                .iter()
                .any(|token| *token && author.contains(&*token));
            if age_days <= BULK_DAYS {
                recent += 1;
            }
            if age_days <= FOREIGN_DAYS && author_foreign {
                foreign.push((lineno, sha, stripped));
                if !subjects.contains_key(&sha) {
                    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/pr_overwrite_guard.py:216:20)
                    subjects.insert(sha, git("log", "-1", "--format=%s", sha).trim().to_string());
                }
            }
        }
        let mut reasons = vec![];
        if (foreign.len() as i64) >= FOREIGN_MIN {
            reasons.push(format!(
                "R1: {} lines added by others within {}d are deleted",
                (foreign.len() as i64),
                FOREIGN_DAYS
            ));
        }
        if recent >= BULK_MIN {
            reasons.push(format!(
                "R2: {} lines added within {}d are deleted (bulk rewrite)",
                recent, BULK_DAYS
            ));
        }
        if !reasons.is_empty() {
            flagged.push(path);
            report.push(format!("### {}", path));
            report.extend(
                reasons
                    .iter()
                    .map(|r| format!("- {}", *r))
                    .collect()
                    .iter()
                    .cloned(),
            );
            let mut by_sha: HashMap<String, Vec<String>> = defaultdict(list);
            for (_, sha, content) in foreign {
                by_sha[(sha) as usize].push(content);
            }
            for (sha, lines) in by_sha.iter() {
                report.push(format!(
                    "- introduced by `{}` {}",
                    sha[unimplemented!()],
                    subjects.get(&sha).cloned().unwrap_or("")
                ));
                for sample in lines[unimplemented!()] {
                    report.push(format!("  - deleted: `{}`", sample[unimplemented!()]));
                }
                if (lines.len() as i64) > 5 {
                    report.push(format!("  - … and {} more", (lines.len() as i64) - 5));
                }
            }
            report.push("".to_string());
        }
    }
    if !flagged.is_empty() {
        println!("{}", "## Overwrite guard: suspicious deletions found\n");
        println!("{}", report.join("\n"));
        println!("{}", "These deletions can silently cancel another PR's work (stale whole-file snapshot). Restore the lines, or, if the removal is intentional, add the PR label `confirm-removals` and re-run.");
        return if args.soft { 0 } else { 1 };
    }
    println!("{}", "overwrite-guard: no suspicious deletions.");
    return 0;
    sys::exit(main());
}
