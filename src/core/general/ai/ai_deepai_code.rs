//! DeepAI Code を限定的なチャット経路として呼び出す。
//!
//! DeepAI Code は公式の画像/動画 API とは別系統で、デスクトップアプリ向けの
//! `https://api.deepai.org/deepai_code` エンドポイントを使う。認証は
//! `Authorization` ではなく `Api-Key` ヘッダで、毎日の無料枠 (Theos) の付与には
//! マシン指紋ヘッダが必要になる（プロトコル実測: magpie-deepaicode の
//! PROTOCOL.md、2026-11 時点）。
//!
//! このモジュールは OmniRush と同じ「独立ルート」方式で、`AI_PROVIDER_ORDER`
//! の自動切替には組み込まない。モデルは固定リストを持たず、キーが設定されて
//! いる時だけ上流の目録を動的取得する。
//!
//! AGO に載せるのは free ティア（Theos を消費しない、`theosPerRequest` が 0）の
//! モデルだけという方針のため、目録のパース段で premier モデルを除外し、
//! 実行段でも free でないモデルは上流へ送らずに弾く。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:17:0)

// UNIMPLEMENTED: import hashlib (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:19:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:20:0)

// UNIMPLEMENTED: import secrets (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:23:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:24:0)

// UNIMPLEMENTED: import aiohttp (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:26:0)

const BASE_URL: &str = "https://api.deepai.org";

const PREFIX: &str = "deepaicode::";

const DEFAULT_MODEL: &str = "muse-ember";

fn configured_default_model() -> String {
    "接頭辞なしの既定モデル ID（環境変数で上書き可）。";
    os::getenv("DEEPAI_DEFAULT_MODEL", DEFAULT_MODEL).strip() || DEFAULT_MODEL
}

fn default_prefixed_model() -> String {
    "ai_preferences に保存する形式 (deepaicode:: 付き) の既定モデル。";
    format!("{}{}", PREFIX, configured_default_model())
}

const USER_AGENT: &str = "AGO-BOT/deepai-code-route";

const MAX_PROMPT_CHARS: i64 = 32000;

const LANE_CANDIDATES: (&str, &str, &str, &str, &str, &str, &str) =
    ("4", "5", "6", "8", "12", "3", "2");

const _SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";

fn __data__models_cache() -> &'static Vec<HashMap<String, Any>> {
    static DATA: std::sync::OnceLock<Vec<HashMap<String, Any>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![])
}

// UNIMPLEMENTED: class DeepAICodeError: inheritance from RuntimeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:59:0)

// UNIMPLEMENTED: class DeepAICodeAuthError: inheritance from DeepAICodeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:63:0)

// UNIMPLEMENTED: class DeepAICodeModelNotAllowedError: inheritance from DeepAICodeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:67:0)

// UNIMPLEMENTED: class DeepAICodeBusy: inheritance from DeepAICodeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:71:0)

fn api_key() -> String {
    "`DEEPAI_CODE_API_KEY` を優先し、無ければ `DEEPAI_API_KEY` を使う。";
    os::getenv("DEEPAI_CODE_API_KEY", "").strip() || os::getenv("DEEPAI_API_KEY", "").strip()
}

fn _base_url() -> String {
    os::getenv("DEEPAI_CODE_BASE_URL", BASE_URL)
        .strip()
        .rstrip("/")
        || BASE_URL
}

fn _raw_machine_id() -> String {
    "Linux のマシンIDを読む。生の値はこの関数の外へ出さない。";
    for path in ("/sys/class/dmi/id/product_uuid", "/etc/machine-id") {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:94:8)
        let mut value = std::fs::read_to_string(&std::path::PathBuf::from(path))
            .unwrap()
            .trim()
            .to_string();
        if value {
            return value;
        }
    }
    "".to_string()
}

fn machine_fingerprint() -> String {
    "日次 Theos 付与の鍵。sha256(小文字化・空白除去した生ID) の hex。\n\n    生のマシンIDそのものは送信もログ出力もしない。\n    ";
    let mut raw = _raw_machine_id()
        .split_whitespace()
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
        .join("")
        .to_lowercase();
    if raw.is_empty() {
        return "".to_string();
    }
    hashlib::sha256(raw.encode("utf-8")).hexdigest()
}

// UNIMPLEMENTED: function build_headers: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:114:0)

fn ensure_system_message(messages: Vec<HashMap<String, Any>>) -> Vec<HashMap<String, Any>> {
    "先頭が system/developer でない場合だけ最小の system を補う。\n\n    既存のメッセージは一切改変しない（上流は先頭ロールの欠落を\n    `400 \"This request is not one DeepAI Code sends.\"` で弾く）。\n    ";
    if !messages.is_empty()
        && unimplemented!()
            .contains(&(messages[0].get(&"role").cloned().unwrap_or("").to_string()).to_lowercase())
    {
        return messages;
    }
    vec![
        HashMap::from([("role", "system"), ("content", _SYSTEM_FALLBACK)]),
        messages,
    ]
}

fn _retry_after(value: Option<String>) -> f64 {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:141:4)
    let mut seconds = if value != () { (value as f64) } else { 30.0 };
    std::cmp::max(1.0, std::cmp::min(seconds, 30.0))
}

fn _raise_for_status(status: i64, payload: Any, headers: HashMap<String, String>) {
    "上流ステータスを安全な例外へ変換する。レーン 426 は呼び出し側で扱う。";
    if (301, 302, 303, 307, 308).contains(&status) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:171:8)
        panic!("raise");
    }
    if status < 400 {
        return;
    }
    if (401, 404).contains(&status) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:179:8)
        panic!("raise");
    }
    if status == 409 {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:183:8)
        panic!("raise");
    }
    if status == 403 {
        let mut detail = "";
        if isinstance(payload, dict) {
            detail = (payload.get("error") || payload.get("detail") || "".to_string());
        }
        if detail.contains("email_unverified") {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:189:12)
            panic!("raise");
        }
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:192:8)
        panic!("raise");
    }
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:193:4)
    panic!("raise");
}

fn _is_free(theos_per_request: Any) -> bool {
    "`theosPerRequest` が 0 のモデルだけを free と判定する。\n\n    値は文字列 \"0\" で来る想定だが、数値 0 や \"0.0\" 等の表記ゆれにも\n    対応するため float 変換で判定する。変換できない値（欠落含む）は\n    コスト不明として free とみなさない（フェイルクローズ）。\n    ";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:233:4)
    return ((theos_per_request.to_string()).trim().to_string() as f64) == 0.0;
}

fn _parse_models(payload: Any) -> Vec<HashMap<String, Any>> {
    "目録を正規化する。\n\n    Responses 専用モデルに加え、free ティアでない（Theos を消費する\n    premier）モデルも AGO の方針としてここで除外する。\n    ";
    if isinstance(payload, dict) {
        let mut raw = payload.get("data", payload.get("models", vec![]));
    } else if isinstance(payload, list) {
        raw = payload;
    } else {
        raw = vec![];
    }
    let mut models = vec![];
    for item in if isinstance(raw, list) { raw } else { vec![] } {
        if !isinstance(item, dict) {
            continue;
        }
        let mut model_id = (item.get("id") || "".to_string()).trim().to_string();
        if model_id.is_empty() {
            continue;
        }
        if (item.get("api") || "".to_string())
            .trim()
            .to_string()
            .to_lowercase()
            == "openai-responses"
        {
            continue;
        }
        if !_is_free(item.get("theosPerRequest")) {
            continue;
        }
        let mut inputs = item.get("input") || vec![];
        models.push(HashMap::from([
            ("id", model_id),
            ("name", (item.get("name") || model_id.to_string())),
            (
                "supports_images",
                if isinstance(inputs, (list, tuple, set)) {
                    inputs.iter().any(|value| {
                        unimplemented!().contains(&(*value.to_string()).to_lowercase())
                    })
                } else {
                    false
                },
            ),
            ("free", true),
        ]));
    }
    sorted(models)
}

fn model_name(model_id: Option<String>) -> String {
    let mut bare = model_id || "".removeprefix(PREFIX);
    for model in __data__models_cache() {
        if model["id"] == bare {
            return (model["name"].to_string());
        }
    }
    bare || "DeepAI Code"
}

fn supports_images(model_id: String) -> bool {
    "目録キャッシュの input に image を含むモデルだけ画像を許可する。";
    let mut bare = model_id || "".removeprefix(PREFIX);
    __data__models_cache()
        .iter()
        .any(|model| *model["id"] == bare && *model.get(&"supports_images").cloned())
}

fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    "目録に対応 efforts の情報が無いため、初版は常に対象外。";
    vec![]
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut TIMEOUT = aiohttp::ClientTimeout();
    let mut _INSTANCE_ID = secrets::token_hex(16);
    let mut _lane_version: Option<String> = None;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:148:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:196:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:213:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:275:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:292:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:328:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:350:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:361:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_deepai_code.py:408:0)
}
