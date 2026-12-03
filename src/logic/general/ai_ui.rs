//! 元: core/general/ai_ui.py
//!
//! AI 既定値・推論設定 UI の純粋ロジック。Discord の Select / View の
//! 構築そのものは配線側で、ここでは選択肢の組み立て・ページング・
//! 設定可否の分岐と文言だけを扱う。

use super::ai::{
    deepai_code, obj, obj_set, omnirush, provider_router, py_str, py_truthy, trunc_chars, Json,
};

/// モデル選択の1ページ件数。
pub const MODEL_PAGE_SIZE: usize = 25;

/// 選択肢1件。
#[derive(Debug, Clone, PartialEq)]
pub struct SelectOptionData {
    pub label: String,
    pub value: String,
    pub default: bool,
}

/// ページ数（最低1）。
pub fn page_count(model_count: usize) -> usize {
    model_count.div_ceil(MODEL_PAGE_SIZE).max(1)
}

/// 現在の設定値（保存値が無ければ DeepAI Code の既定）。
pub fn current_model(saved: Option<String>, env: super::ai::Env<'_>) -> String {
    saved.unwrap_or_else(|| deepai_code::default_prefixed_model(env))
}

/// モデル ID の集合（検証用）。ID が falsy なエントリは含めない。
pub fn model_ids(models: &[Json]) -> Vec<String> {
    models
        .iter()
        .filter(|model| py_truthy(model.get("id")))
        .map(|model| py_str(model.get("id").unwrap()))
        .collect()
}

/// 指定ページの選択肢を組み立てる。ページが空なら既定モデルのみの
/// フォールバック選択肢を返す（原本どおり）。
pub fn page_options(
    models: &[Json],
    page: usize,
    current: &str,
    deepai_default: &str,
) -> Vec<SelectOptionData> {
    let start = page * MODEL_PAGE_SIZE;
    let page_models: &[Json] = if start < models.len() {
        &models[start..(start + MODEL_PAGE_SIZE).min(models.len())]
    } else {
        &[]
    };
    let mut options = Vec::new();
    for model in page_models {
        let model_id = py_str(model.get("id").unwrap_or(&Json::Null));
        let name = model.get("name");
        let mut label = if py_truthy(name) {
            py_str(name.unwrap())
        } else {
            model_id.clone()
        };
        if py_truthy(model.get("requires_training_optin")) {
            label.push_str("（同意が必要）");
        }
        options.push(SelectOptionData {
            label: trunc_chars(&label, 100),
            value: model_id.clone(),
            default: model_id == current,
        });
    }
    if options.is_empty() {
        options.push(SelectOptionData {
            label: deepai_default.to_string(),
            value: deepai_default.to_string(),
            default: false,
        });
    }
    options
}

/// モデル選択の検証。
pub fn validate_selection(selected: &str, models: &[Json]) -> Result<(), String> {
    if model_ids(models).iter().any(|id| id == selected) {
        Ok(())
    } else {
        Err(
            "選択したモデルは現在のモデル一覧にありません。設定画面を開き直してください。"
                .to_string(),
        )
    }
}

/// ページ遷移の検証。通過すれば次のページ番号。
pub fn next_page(page: usize, direction: i64, page_count: usize) -> Result<usize, String> {
    let next = page as i64 + direction;
    if next < 0 || next >= page_count as i64 {
        return Err("そのページは存在しません。設定画面を開き直してください。".to_string());
    }
    Ok(next as usize)
}

/// 設定画面のモデル一覧を組み立てる（`AIDefaultView.create` の整形部）。
/// 各取得結果は配線側が渡す。自動切替エントリは `auto_logical` が
/// Some のとき（ルーター有効時）だけ先頭に入る。
pub fn build_model_list(
    auto_logical: Option<&str>,
    kiosapi_models: &[Json],
    apinex_models: &[Json],
    numes_models: &[Json],
    deepai_choices: &[Json],
    omnirush_choices: &[Json],
) -> Vec<Json> {
    let mut models: Vec<Json> = Vec::new();
    if let Some(logical) = auto_logical {
        let name = if logical.is_empty() {
            "設定済みモデル"
        } else {
            logical
        };
        models.push(obj(vec![
            ("id", Json::Str(provider_router::AUTO_MODEL.into())),
            ("name", Json::Str(format!("自動切替: {name}"))),
        ]));
    }
    for model in kiosapi_models {
        let id = py_str(model.get("id").unwrap_or(&Json::Null));
        models.push(remap_model(
            model,
            &format!("kiosapi::{id}"),
            &format!("KiosAPI · {id}"),
        ));
    }
    for model in apinex_models {
        let id = py_str(model.get("id").unwrap_or(&Json::Null));
        let bare = id.strip_prefix("free/").unwrap_or(&id);
        models.push(remap_model(
            model,
            &format!("apinex::{id}"),
            &format!("APInex Free · {bare}"),
        ));
    }
    for model in numes_models {
        let id = py_str(model.get("id").unwrap_or(&Json::Null));
        models.push(remap_model(
            model,
            &format!("numes::{id}"),
            &format!("Numes · {id}"),
        ));
    }
    models.extend(deepai_choices.iter().cloned());
    models.extend(omnirush_choices.iter().cloned());
    models
}

fn remap_model(model: &Json, new_id: &str, new_name: &str) -> Json {
    let mut pairs = match model {
        Json::Obj(pairs) => pairs.clone(),
        _ => Vec::new(),
    };
    obj_set(&mut pairs, "id", Json::Str(new_id.to_string()));
    obj_set(&mut pairs, "name", Json::Str(new_name.to_string()));
    Json::Obj(pairs)
}

/// AI設定 Embed の説明文。
pub fn ai_settings_description(
    current: &str,
    page: usize,
    page_count: usize,
    total: usize,
) -> String {
    format!(
        "`!ai` で使うデフォルトAIを選択してください。\n現在: `{current}`\n\nチャットモデルを選べます。自動切替を選ぶと設定済みのAPIを順に使います。画像入力は対応モデルのみ利用できます。OmniRushは質問を同サービスへ送信します（[プライバシー](https://omnirush.ai/privacy)）。DeepAI Codeも質問をDeepAIへ送信します（[プライバシー](https://deepai.org/privacy-policy)）。\nモデル一覧 {}/{page_count}ページ（全{total}件）",
        page + 1
    )
}

/// 思考強度設定の可否。
#[derive(Debug, Clone, PartialEq)]
pub enum ReasoningDecision {
    /// 設定可能（対応値の一覧）。
    Show(Vec<String>),
    /// 設定不可（理由文）。
    Unavailable(String),
}

/// 保存モデルに対する思考強度設定の分岐（`ReasoningView.create`）。
pub fn reasoning_decision(model_id: &str) -> ReasoningDecision {
    if model_id == provider_router::AUTO_MODEL {
        return ReasoningDecision::Unavailable(
            "自動切替モデルでは、この思考強度設定を使えません。".to_string(),
        );
    }
    for prefix in ["kiosapi::", "numes::", "deepaicode::"] {
        if let Some(bare) = model_id.strip_prefix(prefix) {
            return ReasoningDecision::Unavailable(format!(
                "モデル `{bare}` はこの接続先の思考強度設定に対応していません。"
            ));
        }
    }
    if let Some(bare) = model_id.strip_prefix("apinex::") {
        let efforts = provider_router::supported_reasoning_efforts("apinex", bare);
        if efforts.is_empty() {
            return ReasoningDecision::Unavailable(format!(
                "APInexモデル `{bare}` は思考強度の設定に対応していません。"
            ));
        }
        return ReasoningDecision::Show(efforts.iter().map(|e| e.to_string()).collect());
    }
    if model_id.starts_with("omnirush::") {
        let efforts = omnirush::supports_reasoning_efforts(model_id);
        if efforts.is_empty() {
            return ReasoningDecision::Unavailable(
                "選択したOmniRushモデルは思考強度を設定できません。".to_string(),
            );
        }
        return ReasoningDecision::Show(efforts.iter().map(|e| e.to_string()).collect());
    }
    // 接頭辞なし（旧プロバイダーの保存値）は DeepAI 既定として扱う。
    ReasoningDecision::Unavailable(format!(
        "モデル `{model_id}` はこの接続先の思考強度設定に対応していません。"
    ))
}

/// 思考強度 Select の選択肢（先頭は「モデルの既定値」）。
pub fn reasoning_options(efforts: &[String], current: Option<&str>) -> Vec<SelectOptionData> {
    let mut options = vec![SelectOptionData {
        label: "モデルの既定値".to_string(),
        value: "__default__".to_string(),
        default: current.is_none(),
    }];
    for effort in efforts {
        options.push(SelectOptionData {
            label: effort.clone(),
            value: effort.clone(),
            default: current == Some(effort.as_str()),
        });
    }
    options
}

/// 思考強度選択の検証。通過すれば設定値（None は既定値へ戻す＝削除）。
pub fn validate_reasoning_selection(
    selected: &str,
    efforts: &[String],
) -> Result<Option<String>, String> {
    if selected == "__default__" {
        return Ok(None);
    }
    if efforts.iter().any(|e| e == selected) {
        return Ok(Some(selected.to_string()));
    }
    Err(
        "選択した思考強度は現在のモデルに対応していません。設定画面を開き直してください。"
            .to_string(),
    )
}

/// 思考強度設定 Embed の説明文。
pub fn reasoning_description(model_id: &str, current: Option<&str>, efforts: &[String]) -> String {
    let current_label = current.unwrap_or("モデルの既定値");
    format!(
        "モデル `{model_id}` の思考強度を選択してください。\n現在: `{current_label}`\n対応値: {}",
        efforts.join(", ")
    )
}

/// 保存完了メッセージ（モデル設定）。
pub fn model_saved_message(selected: &str) -> String {
    format!("デフォルトAIを `{selected}` に設定しました。`!ai プロンプト` で使えます。")
}

/// 保存完了メッセージ（思考強度）。
pub fn reasoning_saved_message(label: &str) -> String {
    format!("思考強度を `{label}` に設定しました。")
}

#[cfg(test)]
mod tests {
    use super::super::ai::{obj, py_str_or_empty};
    use super::*;

    fn model(id: &str, name: Option<&str>) -> Json {
        let mut pairs = vec![("id", Json::Str(id.to_string()))];
        if let Some(name) = name {
            pairs.push(("name", Json::Str(name.to_string())));
        }
        obj(pairs)
    }

    #[test]
    fn page_count_and_options() {
        assert_eq!(MODEL_PAGE_SIZE, 25);
        assert_eq!(page_count(0), 1);
        assert_eq!(page_count(25), 1);
        assert_eq!(page_count(26), 2);
        assert_eq!(page_count(50), 2);
        let models: Vec<Json> = (0..30).map(|i| model(&format!("m{i}"), None)).collect();
        let page0 = page_options(&models, 0, "m3", "deepaicode::muse-ember");
        assert_eq!(page0.len(), 25);
        assert_eq!(page0[3].value, "m3");
        assert!(page0[3].default);
        assert!(!page0[0].default);
        // 名前が無いモデルは ID がラベルになる
        assert_eq!(page0[0].label, "m0");
        let page1 = page_options(&models, 1, "m3", "deepaicode::muse-ember");
        assert_eq!(page1.len(), 5);
        // 空ページはフォールバック選択肢
        let empty = page_options(&[], 0, "x", "deepaicode::muse-ember");
        assert_eq!(
            empty,
            [SelectOptionData {
                label: "deepaicode::muse-ember".to_string(),
                value: "deepaicode::muse-ember".to_string(),
                default: false,
            }]
        );
    }

    #[test]
    fn option_label_optin_and_truncation() {
        let models = vec![obj(vec![
            ("id", Json::Str("x".to_string())),
            ("name", Json::Str("N".to_string())),
            ("requires_training_optin", Json::Bool(true)),
        ])];
        let options = page_options(&models, 0, "", "d");
        assert_eq!(options[0].label, "N（同意が必要）");
        // 100文字で切る
        let models = vec![model("y", Some(&"a".repeat(120)))];
        let options = page_options(&models, 0, "", "d");
        assert_eq!(options[0].label.chars().count(), 100);
    }

    #[test]
    fn selection_and_paging_validation() {
        let models = vec![model("a", None), model("b", None)];
        assert!(validate_selection("a", &models).is_ok());
        assert_eq!(
            validate_selection("zzz", &models).unwrap_err(),
            "選択したモデルは現在のモデル一覧にありません。設定画面を開き直してください。"
        );
        assert_eq!(next_page(0, 1, 2).unwrap(), 1);
        assert_eq!(
            next_page(0, -1, 2).unwrap_err(),
            "そのページは存在しません。設定画面を開き直してください。"
        );
        assert!(next_page(1, 1, 2).is_err());
    }

    #[test]
    fn build_model_list_order() {
        let kios = vec![model("k1", None)];
        let apinex = vec![model("free/a1", None)];
        let numes = vec![model("n1", None)];
        let deepai = vec![model("deepaicode::m1", Some("DeepAI Code · M1"))];
        let omni = vec![model(
            "omnirush::gpt-6-astra",
            Some("OmniRush · GPT 6 Astra"),
        )];
        let list = build_model_list(Some("logical"), &kios, &apinex, &numes, &deepai, &omni);
        let ids: Vec<String> = list.iter().map(|m| py_str_or_empty(m.get("id"))).collect();
        assert_eq!(
            ids,
            [
                "ai/auto",
                "kiosapi::k1",
                "apinex::free/a1",
                "numes::n1",
                "deepaicode::m1",
                "omnirush::gpt-6-astra"
            ]
        );
        let names: Vec<String> = list
            .iter()
            .map(|m| py_str_or_empty(m.get("name")))
            .collect();
        assert_eq!(names[0], "自動切替: logical");
        assert_eq!(names[1], "KiosAPI · k1");
        assert_eq!(names[2], "APInex Free · a1");
        assert_eq!(names[3], "Numes · n1");
        // ルーター無効時は自動切替エントリなし。論理モデル名が空なら「設定済みモデル」
        let list = build_model_list(None, &[], &[], &[], &[], &[]);
        assert!(list.is_empty());
        let list = build_model_list(Some(""), &[], &[], &[], &[], &[]);
        assert_eq!(
            py_str_or_empty(list[0].get("name")),
            "自動切替: 設定済みモデル"
        );
    }

    #[test]
    fn reasoning_decision_branches() {
        match reasoning_decision("ai/auto") {
            ReasoningDecision::Unavailable(m) => {
                assert_eq!(m, "自動切替モデルでは、この思考強度設定を使えません。")
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("kiosapi::m1") {
            ReasoningDecision::Unavailable(m) => {
                assert_eq!(
                    m,
                    "モデル `m1` はこの接続先の思考強度設定に対応していません。"
                )
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("numes::m2") {
            ReasoningDecision::Unavailable(m) => {
                assert!(m.contains("モデル `m2`"))
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("deepaicode::muse-ember") {
            ReasoningDecision::Unavailable(m) => {
                assert!(m.contains("モデル `muse-ember`"))
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("apinex::free/deepseek-v3") {
            ReasoningDecision::Show(efforts) => {
                assert_eq!(efforts, ["low", "medium", "high"])
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("apinex::free/llama-3") {
            ReasoningDecision::Unavailable(m) => {
                assert_eq!(
                    m,
                    "APInexモデル `free/llama-3` は思考強度の設定に対応していません。"
                )
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("omnirush::gpt-6-astra") {
            ReasoningDecision::Show(efforts) => assert_eq!(efforts.len(), 6),
            other => panic!("{other:?}"),
        }
        match reasoning_decision("omnirush::unknown") {
            ReasoningDecision::Unavailable(m) => {
                assert_eq!(m, "選択したOmniRushモデルは思考強度を設定できません。")
            }
            other => panic!("{other:?}"),
        }
        match reasoning_decision("plain-model") {
            ReasoningDecision::Unavailable(m) => {
                assert_eq!(
                    m,
                    "モデル `plain-model` はこの接続先の思考強度設定に対応していません。"
                )
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn reasoning_options_and_description() {
        let efforts = vec!["low".to_string(), "high".to_string()];
        let options = reasoning_options(&efforts, None);
        assert_eq!(options[0].value, "__default__");
        assert!(options[0].default);
        assert!(!options[1].default);
        let options = reasoning_options(&efforts, Some("high"));
        assert!(options[2].default);
        assert_eq!(
            validate_reasoning_selection("__default__", &efforts).unwrap(),
            None
        );
        assert_eq!(
            validate_reasoning_selection("low", &efforts)
                .unwrap()
                .as_deref(),
            Some("low")
        );
        assert_eq!(
            validate_reasoning_selection("max", &efforts).unwrap_err(),
            "選択した思考強度は現在のモデルに対応していません。設定画面を開き直してください。"
        );
        assert_eq!(
            reasoning_description("apinex::free/deepseek-v3", None, &efforts),
            "モデル `apinex::free/deepseek-v3` の思考強度を選択してください。\n現在: `モデルの既定値`\n対応値: low, high"
        );
        let desc = ai_settings_description("deepaicode::muse-ember", 0, 1, 3);
        assert!(desc.contains("現在: `deepaicode::muse-ember`"));
        assert!(desc.contains("モデル一覧 1/1ページ（全3件）"));
    }
}
