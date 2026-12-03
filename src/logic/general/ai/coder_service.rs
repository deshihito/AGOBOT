//! 元: core/general/ai/coder_service.py
//!
//! AGO Coder ハーネスの CLI 出力から結果を取り出す純粋ロジック。
//! ハーネスの実行自体は対象外。成果物ファイルの読み取りは関数で受ける。

use super::{env_or, parse_py_float, Env};
use std::path::{Path, PathBuf};

/// タスクに前置する指示文。
pub const TASK_PREAMBLE: &str = "あなたはAGO Coderです。次の質問に、日本語で簡潔に回答してください。このリポジトリを実際に読み取り調査した内容に基づいて答えてください。plan モードのため、ファイルの編集は行わず、調査結果と回答だけを最終テキストとして出力してください。\n\n質問: ";

/// タイムアウト秒（`AGO_CODER_TIMEOUT`、解釈不能なら 240）。
pub fn timeout_seconds(env: Env<'_>) -> f64 {
    let raw = env_or(env, "AGO_CODER_TIMEOUT");
    if raw.is_empty() {
        return 240.0;
    }
    parse_py_float(&raw).unwrap_or(240.0)
}

/// プロファイル名（`AGO_CODER_PROFILE`、空なら "main"）。
pub fn profile_name(env: Env<'_>) -> String {
    let raw = env("AGO_CODER_PROFILE")
        .unwrap_or_else(|| "main".to_string())
        .trim()
        .to_string();
    if raw.is_empty() {
        "main".to_string()
    } else {
        raw
    }
}

/// walkthrough.md の `## Result` 節を取り出す（原本の正規表現相当）。
fn extract_walkthrough_result(text: &str) -> Option<String> {
    let marker = "## Result";
    let start = text.find(marker)?;
    let rest = &text[start + marker.len()..];
    // \s*\n: 空白（改行含む）を読み飛ばしてから改行を1つ消費する相当。
    let mut idx = 0;
    let bytes = rest.as_bytes();
    while idx < bytes.len() && (bytes[idx] as char).is_whitespace() && bytes[idx] != b'\n' {
        idx += 1;
    }
    // 正規表現の \s*\n は改行までの空白と改行そのものに一致する
    let mut scan = 0;
    let mut body_start: Option<usize> = None;
    while scan < bytes.len() {
        let c = bytes[scan] as char;
        if c == '\n' {
            body_start = Some(scan + 1);
            break;
        }
        if !c.is_whitespace() {
            return None;
        }
        scan += 1;
    }
    let _ = idx;
    let body_start = body_start?;
    let body = &rest[body_start..];
    let end = body.find("\n## ").unwrap_or(body.len());
    Some(body[..end].trim().to_string())
}

/// CLI 出力から (status, final_text) を取り出す。
/// 構造化成果物（run_dir の implementation_plan.md / walkthrough.md）が
/// 読めればそちらを優先する。`read_file` は成果物読み取り口。
pub fn extract_result(
    stdout: &str,
    read_file: &dyn Fn(&Path) -> Option<String>,
) -> (String, String) {
    let marker = "=== RESULT ===";
    let section = match stdout.find(marker) {
        Some(index) => &stdout[index + marker.len()..],
        None => stdout,
    };
    let mut status = String::new();
    let mut run_dir = String::new();
    let mut body_lines: Vec<&str> = Vec::new();
    for line in section.lines() {
        let stripped = line.trim();
        if let Some(rest) = stripped.strip_prefix("status:") {
            status = rest.split_whitespace().next().unwrap_or("").to_string();
            continue;
        }
        if stripped.starts_with("tokens:") || stripped.starts_with("diff stat:") {
            continue;
        }
        if let Some(rest) = stripped.strip_prefix("artifacts:") {
            run_dir = rest.trim().to_string();
            continue;
        }
        body_lines.push(line);
    }
    if !run_dir.is_empty() {
        for name in ["implementation_plan.md", "walkthrough.md"] {
            let path: PathBuf = Path::new(&run_dir).join(name);
            let Some(content) = read_file(&path) else {
                continue;
            };
            let mut text = content.trim().to_string();
            if text.is_empty() {
                continue;
            }
            if name == "walkthrough.md" {
                if let Some(result) = extract_walkthrough_result(&text) {
                    text = result;
                }
            }
            if !text.is_empty() {
                return (status, text);
            }
        }
    }
    (status, body_lines.join("\n").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    fn no_file(_: &Path) -> Option<String> {
        None
    }

    #[test]
    fn timeout_and_profile_match_python() {
        // オラクル: coder_timeout / coder_profile
        let env = env_from(&[]);
        assert_eq!(timeout_seconds(&env), 240.0);
        assert_eq!(profile_name(&env), "main");
        let env = env_from(&[("AGO_CODER_TIMEOUT", "abc")]);
        assert_eq!(timeout_seconds(&env), 240.0);
        let env = env_from(&[("AGO_CODER_TIMEOUT", "12.5")]);
        assert_eq!(timeout_seconds(&env), 12.5);
    }

    #[test]
    fn extract_result_matches_python() {
        // オラクル: coder_extract_plain
        let (status, text) = extract_result(
            "header\n=== RESULT ===\nstatus: success extra\ntokens: 123\ndiff stat: 3 files\nanswer line1\nanswer line2\n",
            &no_file,
        );
        assert_eq!(status, "success");
        assert_eq!(text, "answer line1\nanswer line2");
        // オラクル: coder_extract_no_marker
        let (status, text) = extract_result("just text\nstatus: failed\n", &no_file);
        assert_eq!(status, "failed");
        assert_eq!(text, "just text");
        // オラクル: coder_extract_artifacts_missing
        let (status, text) = extract_result(
            "=== RESULT ===\nstatus: success\nartifacts: /nonexistent-dir-xyz\nbody text\n",
            &no_file,
        );
        assert_eq!(status, "success");
        assert_eq!(text, "body text");
    }

    #[test]
    fn extract_result_prefers_artifacts() {
        let reader = |path: &Path| -> Option<String> {
            if path.ends_with("implementation_plan.md") {
                Some("  計画の本文  ".to_string())
            } else {
                None
            }
        };
        let (status, text) = extract_result(
            "=== RESULT ===\nstatus: success\nartifacts: /run/dir\nbody text\n",
            &reader,
        );
        assert_eq!(status, "success");
        assert_eq!(text, "計画の本文");
        // walkthrough は ## Result 節だけを使う
        let reader = |path: &Path| -> Option<String> {
            if path.ends_with("walkthrough.md") {
                Some("前置き\n## Result\n結果の本文\n## Next\n別節".to_string())
            } else {
                None
            }
        };
        let (_, text) = extract_result(
            "=== RESULT ===\nstatus: success\nartifacts: /run/dir\nbody\n",
            &reader,
        );
        assert_eq!(text, "結果の本文");
    }
}
