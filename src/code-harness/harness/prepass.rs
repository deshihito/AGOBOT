//! Deterministic project map, computed by the harness before a run.
//!
//! Measured failure (2026-11-30): on an open-ended "review this repo" task
//! the model spent most of its step budget and context re-deriving basic
//! facts — the file tree, which files are big, where the entry points are,
//! how tests run — and reached the step limit with zero findings. Those
//! facts are deterministic, so the harness measures them itself (zero
//! model steps) and injects the map into the system prompt. The model's
//! budget is then spent reading code, not surveying.
//!
//! The map is bounded and never raises: on any failure it returns "".

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:13:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:17:0)

// UNIMPLEMENTED: import tools (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:20:0)

const MAX_MAP_CHARS: i64 = 6000;

const _MAX_COUNT_BYTES: i64 = 2000000;

fn _git_files(root: Path) -> Option<Vec<String>> {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:27:4)
    let mut proc = subprocess::run(vec!["git", "-C", (root.to_string()), "ls-files"]);
    if proc.returncode != 0 {
        return None;
    }
    Some(
        proc.stdout
            .splitlines()
            .iter()
            .filter(|line| **line.strip())
            .map(|line| *line)
            .collect(),
    )
}

fn _walk_files(root: Path) -> Vec<String> {
    let mut out = vec![];
    for (dirpath, dirnames, filenames) in os::walk(root) {
        dirnames[unimplemented!()] = sorted(
            dirnames
                .iter()
                .filter(|d| !SKIP_DIRS.contains(&**d))
                .map(|d| *d)
                .collect(),
        );
        for name in {
            let mut __v = filenames.clone();
            __v.sort();
            __v
        } {
            out.push(
                (std::path::PathBuf::from(dirpath)
                    .join(name)
                    .relative_to(root)
                    .to_string()),
            );
        }
    }
    out
}

fn _child_repos(root: Path) -> Vec<Path> {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:47:4)
    return sorted(
        root.iterdir()
            .iter()
            .filter(|p| **p.is_dir() && **p / ".git".exists())
            .map(|p| *p)
            .collect(),
    );
}

fn _count_lines(path: Path) -> Option<i64> {
    "Line count for text files; None for binary or oversized files.";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:56:4)
    if path.stat().st_size > _MAX_COUNT_BYTES {
        return None;
    }
    let mut data = path.read_bytes();
    if data[unimplemented!()].contains(&unimplemented!()) {
        return None;
    }
    if !data {
        return Some(0);
    }
    Some(
        data.count(unimplemented!())
            + if data.endswith(unimplemented!()) {
                0
            } else {
                1
            },
    )
}

fn _repo_map(root: Path, prefix: String) -> String {
    let mut files = _git_files(root);
    if files == () {
        files = Some(_walk_files(root));
    }
    files = files
        .iter()
        .filter(|f| !is_denied(std::path::PathBuf::from(**f)) && !**f.starts_with(".ago-harness/"))
        .map(|f| *f)
        .collect();
    let mut lines_by_file: HashMap<String, i64> = HashMap::new();
    let mut binary = 0;
    for rel in files {
        let mut n = _count_lines(root / rel);
        if n == () {
            binary += 1;
        } else {
            lines_by_file.insert(rel, n);
        }
    }
    let mut total_lines = sum(lines_by_file.values());
    let mut out = vec![format!(
        "{}files: {} ({} text, {} binary/other), total lines: {}",
        prefix,
        (files.len() as i64),
        (lines_by_file.len() as i64),
        binary,
        total_lines
    )];
    let mut dirs: HashMap<String, Vec<i64>> = HashMap::new();
    for rel in files {
        let mut top = if rel.contains("/") {
            rel.split("/")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()[0]
        } else {
            "(root)"
        };
        let mut d = dirs.setdefault(top, vec![0, 0]);
        d[0] += 1;
        d[1] += lines_by_file.get(&rel).cloned().unwrap_or(0);
    }
    if dirs {
        out.push("by directory (files / lines):".to_string());
        for (name, (fc, lc)) in sorted(dirs.iter())[unimplemented!()] {
            out.push(format!("  {}: {} / {}", name, fc, lc));
        }
    }
    let mut largest = sorted(lines_by_file.iter())[unimplemented!()];
    if largest {
        out.push("largest files (lines):".to_string());
        for (rel, n) in largest {
            out.push(unimplemented!());
        }
    }
    let mut detected = _detect_commands(root, set(files));
    if !detected.is_empty() {
        out.push("detected commands / entry points:".to_string());
        out.extend(
            detected
                .iter()
                .map(|d| format!("  {}", *d))
                .collect()
                .iter()
                .cloned(),
        );
    }
    out.join("\n")
}

// UNIMPLEMENTED: function _detect_commands: parameter `files` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:113:0)

// UNIMPLEMENTED: function build_project_map: parameter `root` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/prepass.py:149:0)

fn main() {}
