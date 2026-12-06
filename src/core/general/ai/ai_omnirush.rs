//! OmniRush CLIを限定的なチャット経路として呼び出す。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:4:0)

// UNIMPLEMENTED: import shutil (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:8:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:9:0)

const DEFAULT_CLI_TIMEOUT_SECONDS: i64 = 300;

const MIN_CLI_TIMEOUT_SECONDS: i64 = 30;

const MAX_CLI_TIMEOUT_SECONDS: i64 = 600;

const MAX_PROMPT_CHARS: i64 = 32000;

const MODEL_CHOICES: (&[(&str, &str)], &[(&str, &str)], &[(&str, &str)]) = (
    &[
        ("id", "omnirush::gpt-6-astra"),
        ("name", "OmniRush · GPT 6 Astra"),
    ],
    &[
        ("id", "omnirush::gpt-6.1-sol"),
        ("name", "OmniRush · GPT 6.1 Sol"),
    ],
    &[
        ("id", "omnirush::gpt-6-sol"),
        ("name", "OmniRush · GPT 6 Sol"),
    ],
);

const REASONING_EFFORTS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];

const _SYSTEM_INSTRUCTION: &str = "あなたはDiscord上の質問に答える日本語アシスタントです。簡潔かつ正確に回答してください。これは通常のチャットです。ファイルを読んだり変更したりせず、コマンドやツールを実行せず、質問文に直接回答してください。";

// UNIMPLEMENTED: class OmniRushError: inheritance from RuntimeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:37:0)

// UNIMPLEMENTED: class OmniRushUnavailable: inheritance from OmniRushError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:41:0)

// UNIMPLEMENTED: class OmniRushLoginRequired: inheritance from OmniRushError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:45:0)

// UNIMPLEMENTED: class OmniRushBusy: inheritance from OmniRushError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:49:0)

fn cli_path() -> Option<String> {
    "PATH、明示設定、npm-global、nvmのユーザー領域からCLIを探す。";
    let mut configured = os::getenv("OMNIRUSH_CLI_PATH", "").strip();
    if configured {
        let mut expanded = os.path.abspath(os.path.expanduser(configured));
        if os.path.isfile(expanded) && os::access(expanded, os.X_OK) {
            return Some(expanded);
        }
        let mut found = shutil::which(configured);
        if found {
            return Some(found);
        }
        return None;
    }
    found = shutil::which("omnirush");
    if found {
        return Some(found);
    }
    let mut home = Path.home();
    let mut candidates: Vec<Path> = vec![];
    let mut npm_prefix = os::getenv("NPM_CONFIG_PREFIX")
        || os::getenv("npm_config_prefix")
        || (home / ".npm-global".to_string()).strip();
    if npm_prefix {
        candidates.push(std::path::PathBuf::from(npm_prefix).expanduser() / "bin" / "omnirush");
    }
    candidates.extend(
        (
            std::path::PathBuf::from("/usr/local/bin/omnirush"),
            std::path::PathBuf::from("/usr/bin/omnirush"),
        )
            .iter()
            .cloned(),
    );
    let mut nvm_root = home / ".nvm" / "versions" / "node";
    candidates.extend(nvm_root.glob("*/bin/omnirush").iter().cloned());
    for candidate in candidates {
        if candidate.is_file() && os::access(candidate, os.X_OK) {
            return Some((candidate.to_string()));
        }
    }
    None
}

fn model_choices() -> Vec<HashMap<String, String>> {
    "OmniRushがこのBot実行ユーザーから利用できる時だけ選択肢を返す。";
    if cli_path() {
        MODEL_CHOICES.iter().map(|item| dict(*item)).collect()
    } else {
        vec![]
    }
}

fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    if MODEL_IDS.contains(&model_id) {
        REASONING_EFFORTS.copy()
    } else {
        vec![]
    }
}

fn model_name(model_id: Option<String>) -> String {
    MODEL_NAMES.get(model_id || "", "OmniRush")
}

fn cli_timeout_seconds() -> i64 {
    "`.env` で指定されたCLI待機時間を安全な範囲へ丸める。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:112:4)
    let mut configured = (os::getenv("OMNIRUSH_TIMEOUT_SECONDS", "") as i64);
    std::cmp::max(
        MIN_CLI_TIMEOUT_SECONDS,
        std::cmp::min(MAX_CLI_TIMEOUT_SECONDS, configured),
    )
}

fn main() {
    let mut MODEL_IDS = HashMap::from([
        ("omnirush::gpt-6-astra", ()),
        ("omnirush::gpt-6.1-sol", "gpt-6.1-sol"),
        ("omnirush::gpt-6-sol", "gpt-6-sol"),
    ]);
    let mut MODEL_NAMES = unimplemented!();
    let mut _request_lock = asyncio::Lock();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_omnirush.py:119:0)
}
