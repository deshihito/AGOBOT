//! クイックパレット `/quick` のロジック部。
//! 元: core/general/quick/cog.py ＋ core/general/action_registry.py の
//! convert_param_input / validate_params
//!
//! `/quick` 本体は実行ロジックを持たず、レジストリ検索と引数補完の
//! 判定だけを行う。Discord 配線（dispatch 委譲・モーダル・ビュー）は
//! 対象外で、ここでは次を移植する:
//! - パレット対象の抽出と部分一致フィルタ（オートコンプリート候補生成）
//! - アクション解決（未検出／引数不足の判定と表示文言）
//! - モーダル文字列入力の型変換（convert_param_input）
//! - 保存済み params の検証（validate_params）
//!
//! Python 版との差分:
//! - レジストリ本体（ActionRegistry の構築）は未移植のため、ActionSpec の
//!   一覧を引数で受ける形にした。配線側がレジストリを持つ想定。
//! - 値の型は dict/Any ではなく ParamValue enum で表す。choice の値は
//!   文字列前提（Python 版の choices 値も実運用は文字列）。
//! - ParamSpec / ActionSpec の生成時検証（__post_init__）は移植していない。
//! - int 変換は Python の int() が受けるアンダースコア区切り等を受けない。

use std::collections::BTreeMap;

pub const AUTOCOMPLETE_LIMIT: usize = 25;

/// パラメータ値（Python 版の Any に対応する型付き表現）。
#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Bool(bool),
    Int(i64),
    Number(f64),
    Text(String),
}

/// アクションの引数1件の型付き定義（action_registry.ParamSpec）。
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub name: String,
    pub label: String,
    /// "text" / "int" / "number" / "bool" / "choice" / "member" /
    /// "user" / "channel" / "role" / "duration"
    pub param_type: String,
    pub required: bool,
    pub default: Option<ParamValue>,
    /// (表示ラベル, 値) の組。choice 型でのみ使う。
    pub choices: Vec<(String, String)>,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub help: String,
}

impl ParamSpec {
    /// 表示用ラベル（label が空なら name。Python 版の `label or name`）。
    pub fn label_or_name(&self) -> &str {
        if self.label.is_empty() {
            &self.name
        } else {
            &self.label
        }
    }
}

/// アクション（機能）1件の定義（action_registry.ActionSpec）。
#[derive(Debug, Clone, PartialEq)]
pub struct ActionSpec {
    /// "{root}:{value}" 形式の ID。
    pub id: String,
    pub root: String,
    pub value: String,
    pub label: String,
    pub genre: String,
    pub genre_label: String,
    pub description: String,
    pub keywords: Vec<String>,
    pub params: Vec<ParamSpec>,
    pub permission: Option<String>,
    pub risk: String,
    pub surfaces: Vec<String>,
}

impl ActionSpec {
    pub fn has_surface(&self, surface: &str) -> bool {
        self.surfaces.iter().any(|s| s == surface)
    }
}

/// パレット対象（surfaces に "palette" を含む）アクションの一覧。
pub fn palette_actions(specs: &[ActionSpec]) -> Vec<&ActionSpec> {
    specs.iter().filter(|s| s.has_surface("palette")).collect()
}

fn matches(spec: &ActionSpec, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_lowercase();
    let mut haystacks: Vec<&str> = vec![
        spec.label.as_str(),
        spec.id.as_str(),
        spec.value.as_str(),
        spec.genre.as_str(),
        spec.genre_label.as_str(),
        spec.description.as_str(),
    ];
    haystacks.extend(spec.keywords.iter().map(|k| k.as_str()));
    haystacks
        .into_iter()
        .filter(|text| !text.is_empty())
        .any(|text| text.to_lowercase().contains(&needle))
}

/// 入力文字列で label／keywords／id／genre に部分一致フィルタし、最大 limit 件を返す。
pub fn filter_palette_actions<'a>(
    query: &str,
    specs: &'a [ActionSpec],
    limit: usize,
) -> Vec<&'a ActionSpec> {
    let query = query.trim();
    palette_actions(specs)
        .into_iter()
        .filter(|spec| matches(spec, query))
        .take(limit)
        .collect()
}

/// オートコンプリート候補1件（表示「ジャンル名 / ラベル」、値は action id）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocompleteChoice {
    pub name: String,
    pub value: String,
}

/// オートコンプリート候補の一覧（上限 AUTOCOMPLETE_LIMIT）。
pub fn autocomplete_choices(query: &str, specs: &[ActionSpec]) -> Vec<AutocompleteChoice> {
    filter_palette_actions(query, specs, AUTOCOMPLETE_LIMIT)
        .into_iter()
        .map(|spec| AutocompleteChoice {
            name: format!("{} / {}", spec.genre_label, spec.label),
            value: spec.id.clone(),
        })
        .collect()
}

/// 値が無いと実行できない required 引数の一覧。
pub fn missing_required_params(spec: &ActionSpec) -> Vec<&ParamSpec> {
    spec.params.iter().filter(|p| p.required).collect()
}

/// アクション解決の結果（QuickCog.quick の分岐）。
#[derive(Debug, PartialEq)]
pub enum QuickResolution<'a> {
    /// そのまま dispatch できる。
    Ready(&'a ActionSpec),
    /// required 引数が不足しているため補完ビューを挟む。
    NeedsParams(&'a ActionSpec, Vec<&'a ParamSpec>),
    /// 見つからない（palette 対象外を含む）。
    NotFound,
}

/// 未検出時の表示文言（cog.py の文言どおり）。
pub const NOT_FOUND_MESSAGE: &str = "その機能は見つかりませんでした。候補から選んでください。";

/// action 文字列からアクションを解決する（cog.py の quick 本体の判定部）。
pub fn resolve_action<'a>(specs: &'a [ActionSpec], action: &str) -> QuickResolution<'a> {
    let action = action.trim();
    let Some(spec) = specs.iter().find(|s| s.id == action) else {
        return QuickResolution::NotFound;
    };
    if !spec.has_surface("palette") {
        return QuickResolution::NotFound;
    }
    let missing = missing_required_params(spec);
    if missing.is_empty() {
        QuickResolution::Ready(spec)
    } else {
        QuickResolution::NeedsParams(spec, missing)
    }
}

/// 引数不足時の案内文（cog.py の文言どおり）。
pub fn missing_params_text(spec: &ActionSpec, missing: &[&ParamSpec]) -> String {
    let names = missing
        .iter()
        .map(|p| p.label_or_name())
        .collect::<Vec<_>>()
        .join("、");
    format!(
        "「{}」には引数（{}）が必要です。入力がなければ実行しません。",
        spec.label, names
    )
}

/// モーダルの文字列入力を ParamSpec の型に変換する（変換できなければ Err）。
///
/// 元: action_registry.convert_param_input。エラーメッセージは原文どおり。
pub fn convert_param_input(param: &ParamSpec, raw: &str) -> Result<ParamValue, String> {
    let label = param.label_or_name();
    let raw = raw.trim();
    match param.param_type.as_str() {
        "int" => {
            if let Ok(value) = raw.parse::<i64>() {
                return Ok(ParamValue::Int(value));
            }
            if let Ok(value) = raw.parse::<f64>() {
                if value.fract() == 0.0 && value.abs() <= i64::MAX as f64 {
                    return Ok(ParamValue::Int(value as i64));
                }
            }
            Err(format!("{label}は整数で入力してください。"))
        }
        "number" | "duration" => match raw.parse::<f64>() {
            Ok(value) => Ok(ParamValue::Number(value)),
            Err(_) => Err(format!("{label}は数値で入力してください。")),
        },
        "bool" => {
            let lowered = raw.to_lowercase();
            if ["true", "on", "オン", "有効", "yes", "1"].contains(&lowered.as_str()) {
                Ok(ParamValue::Bool(true))
            } else if ["false", "off", "オフ", "無効", "no", "0"].contains(&lowered.as_str()) {
                Ok(ParamValue::Bool(false))
            } else {
                Err(format!("{label}はオン/オフで入力してください。"))
            }
        }
        "choice" => {
            for (choice_label, choice_value) in &param.choices {
                if raw == choice_value || raw == choice_label {
                    return Ok(ParamValue::Text(choice_value.clone()));
                }
            }
            Err(format!("{label}は選択肢の中から入力してください。"))
        }
        "member" | "user" | "channel" | "role" => {
            // メンション等から数字だけを抜き出す（Python 版は正規表現 \D 除去）。
            let digits: String = raw
                .chars()
                .filter(|c| c.is_ascii_digit() || ('０'..='９').contains(c))
                .map(|c| {
                    if ('０'..='９').contains(&c) {
                        char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c)
                    } else {
                        c
                    }
                })
                .collect();
            if digits.is_empty() {
                return Err(format!("{label}は対象を指定してください。"));
            }
            match digits.parse::<i64>() {
                Ok(value) => Ok(ParamValue::Int(value)),
                Err(_) => Err(format!("{label}は対象を指定してください。")),
            }
        }
        _ => Ok(ParamValue::Text(raw.to_string())),
    }
}

/// Python の float 表示（5.0 → "5.0"、5.5 → "5.5"）。範囲エラー文言用。
fn py_float_str(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

fn check_param_range(param: &ParamSpec, value: f64) -> Result<(), String> {
    let label = param.label_or_name();
    if let Some(min) = param.min_value {
        if value < min {
            return Err(format!(
                "{label}: {} 以上で指定してください。",
                py_float_str(min)
            ));
        }
    }
    if let Some(max) = param.max_value {
        if value > max {
            return Err(format!(
                "{label}: {} 以下で指定してください。",
                py_float_str(max)
            ));
        }
    }
    Ok(())
}

fn validate_param_value(param: &ParamSpec, value: &ParamValue) -> Result<ParamValue, String> {
    let label = param.label_or_name();
    match param.param_type.as_str() {
        "bool" => match value {
            ParamValue::Bool(b) => Ok(ParamValue::Bool(*b)),
            _ => Err(format!("{label}: オン/オフで指定してください。")),
        },
        "int" => match value {
            ParamValue::Int(v) => {
                check_param_range(param, *v as f64)?;
                Ok(ParamValue::Int(*v))
            }
            _ => Err(format!("{label}: 整数で指定してください。")),
        },
        "number" | "duration" => match value {
            ParamValue::Int(v) => {
                check_param_range(param, *v as f64)?;
                Ok(ParamValue::Number(*v as f64))
            }
            ParamValue::Number(v) => {
                check_param_range(param, *v)?;
                Ok(ParamValue::Number(*v))
            }
            _ => Err(format!("{label}: 数値で指定してください。")),
        },
        "choice" => {
            let ok = matches!(value, ParamValue::Text(text)
                if param.choices.iter().any(|(_, v)| v == text));
            if ok {
                Ok(value.clone())
            } else {
                Err(format!("{label}: 選択肢の中から指定してください。"))
            }
        }
        "text" => match value {
            ParamValue::Text(_) => Ok(value.clone()),
            _ => Err(format!("{label}: 文字列で指定してください。")),
        },
        // member / user / channel / role は Discord の ID（整数）だけを受ける。
        _ => match value {
            ParamValue::Int(v) => Ok(ParamValue::Int(*v)),
            _ => Err(format!("{label}: ID（整数）で指定してください。")),
        },
    }
}

/// 保存された params を ActionSpec の ParamSpec で検証し、検証済みを返す。
///
/// 未知のキー・型違い・範囲外・choices 外があれば Err。未指定のキーは
/// 検証しない（部分指定が前提で、未設定分は実行側の既定値に任せる）。
/// 戻り値は入力順を保つ。
pub fn validate_params(
    spec: &ActionSpec,
    params: &[(String, ParamValue)],
) -> Result<Vec<(String, ParamValue)>, String> {
    let by_name: BTreeMap<&str, &ParamSpec> =
        spec.params.iter().map(|p| (p.name.as_str(), p)).collect();
    let mut cleaned = Vec::new();
    for (name, value) in params {
        let Some(param) = by_name.get(name.as_str()) else {
            return Err(format!("{}: 未知のパラメータです: {}", spec.label, name));
        };
        cleaned.push((name.clone(), validate_param_value(param, value)?));
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(name: &str, label: &str, param_type: &str) -> ParamSpec {
        ParamSpec {
            name: name.to_string(),
            label: label.to_string(),
            param_type: param_type.to_string(),
            required: false,
            default: None,
            choices: Vec::new(),
            min_value: None,
            max_value: None,
            help: String::new(),
        }
    }

    fn spec(id: &str, label: &str, surfaces: &[&str]) -> ActionSpec {
        let (root, value) = id.split_once(':').unwrap();
        ActionSpec {
            id: id.to_string(),
            root: root.to_string(),
            value: value.to_string(),
            label: label.to_string(),
            genre: "game".to_string(),
            genre_label: "ゲーム".to_string(),
            description: String::new(),
            keywords: Vec::new(),
            params: Vec::new(),
            permission: None,
            risk: "safe".to_string(),
            surfaces: surfaces.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn palette_filter_and_choices() {
        let mut dice = spec("game:dice", "ダイス", &["panel", "palette"]);
        dice.keywords = vec!["さいころ".to_string()];
        let panel_only = spec("game:secret", "秘密", &["panel"]);
        let specs = vec![dice, panel_only];
        assert_eq!(palette_actions(&specs).len(), 1);
        // キーワード・ラベル・id の部分一致（大文字小文字を区別しない）。
        assert_eq!(filter_palette_actions("さい", &specs, 25).len(), 1);
        assert_eq!(filter_palette_actions("ダイス", &specs, 25).len(), 1);
        assert_eq!(filter_palette_actions("DICE", &specs, 25).len(), 1);
        assert_eq!(filter_palette_actions("", &specs, 25).len(), 1);
        assert_eq!(filter_palette_actions("zzz", &specs, 25).len(), 0);
        // limit で切る。
        assert_eq!(filter_palette_actions("", &specs, 0).len(), 0);
        let choices = autocomplete_choices("", &specs);
        assert_eq!(
            choices,
            vec![AutocompleteChoice {
                name: "ゲーム / ダイス".to_string(),
                value: "game:dice".to_string()
            }]
        );
    }

    #[test]
    fn resolve_action_branches() {
        let mut with_param = spec("general:pay", "支払い", &["palette"]);
        let mut p = param("amount", "金額", "int");
        p.required = true;
        with_param.params = vec![p];
        let plain = spec("game:dice", "ダイス", &["palette"]);
        let off_palette = spec("game:hidden", "隠し", &["panel"]);
        let specs = vec![with_param, plain, off_palette];
        assert!(matches!(
            resolve_action(&specs, " game:dice "),
            QuickResolution::Ready(_)
        ));
        match resolve_action(&specs, "general:pay") {
            QuickResolution::NeedsParams(found, missing) => {
                assert_eq!(found.id, "general:pay");
                assert_eq!(missing.len(), 1);
                assert_eq!(
                    missing_params_text(found, &missing),
                    "「支払い」には引数（金額）が必要です。入力がなければ実行しません。"
                );
            }
            other => panic!("expected NeedsParams, got {other:?}"),
        }
        assert_eq!(
            resolve_action(&specs, "game:hidden"),
            QuickResolution::NotFound
        );
        assert_eq!(
            resolve_action(&specs, "game:nope"),
            QuickResolution::NotFound
        );
    }

    #[test]
    fn convert_matches_python_oracle() {
        let p_int = param("count", "回数", "int");
        assert_eq!(convert_param_input(&p_int, "42"), Ok(ParamValue::Int(42)));
        assert_eq!(convert_param_input(&p_int, "3.0"), Ok(ParamValue::Int(3)));
        assert_eq!(
            convert_param_input(&p_int, "3.5"),
            Err("回数は整数で入力してください。".to_string())
        );
        assert_eq!(
            convert_param_input(&p_int, "abc"),
            Err("回数は整数で入力してください。".to_string())
        );
        let p_num = param("ratio", "割合", "number");
        assert_eq!(
            convert_param_input(&p_num, "2.5"),
            Ok(ParamValue::Number(2.5))
        );
        assert_eq!(
            convert_param_input(&p_num, "x"),
            Err("割合は数値で入力してください。".to_string())
        );
        let p_bool = param("flag", "フラグ", "bool");
        assert_eq!(
            convert_param_input(&p_bool, "オン"),
            Ok(ParamValue::Bool(true))
        );
        assert_eq!(
            convert_param_input(&p_bool, "OFF"),
            Ok(ParamValue::Bool(false))
        );
        assert_eq!(
            convert_param_input(&p_bool, "maybe"),
            Err("フラグはオン/オフで入力してください。".to_string())
        );
        let mut p_choice = param("mode", "モード", "choice");
        p_choice.choices = vec![
            ("簡単".to_string(), "easy".to_string()),
            ("難しい".to_string(), "hard".to_string()),
        ];
        assert_eq!(
            convert_param_input(&p_choice, "簡単"),
            Ok(ParamValue::Text("easy".to_string()))
        );
        assert_eq!(
            convert_param_input(&p_choice, "hard"),
            Ok(ParamValue::Text("hard".to_string()))
        );
        assert_eq!(
            convert_param_input(&p_choice, "x"),
            Err("モードは選択肢の中から入力してください。".to_string())
        );
        let p_member = param("target", "対象", "member");
        assert_eq!(
            convert_param_input(&p_member, "<@123456>"),
            Ok(ParamValue::Int(123456))
        );
        assert_eq!(
            convert_param_input(&p_member, "abc"),
            Err("対象は対象を指定してください。".to_string())
        );
        let p_text = param("word", "言葉", "text");
        assert_eq!(
            convert_param_input(&p_text, " hello "),
            Ok(ParamValue::Text("hello".to_string()))
        );
    }

    #[test]
    fn validate_matches_python_oracle() {
        let p_int = param("count", "回数", "int");
        let mut p_ranged = param("n2", "数2", "int");
        p_ranged.min_value = Some(5.0);
        p_ranged.max_value = Some(10.0);
        let p_bool = param("flag", "フラグ", "bool");
        let mut p_choice = param("mode", "モード", "choice");
        p_choice.choices = vec![
            ("簡単".to_string(), "easy".to_string()),
            ("難しい".to_string(), "hard".to_string()),
        ];
        let p_text = param("word", "言葉", "text");
        let p_member = param("target", "対象", "member");
        let mut s = spec("general:test", "テスト", &["palette"]);
        s.params = vec![p_int, p_ranged, p_bool, p_choice, p_text, p_member];
        let one = |name: &str, v: ParamValue| vec![(name.to_string(), v)];

        assert_eq!(
            validate_params(&s, &one("count", ParamValue::Int(3))),
            Ok(one("count", ParamValue::Int(3)))
        );
        assert_eq!(
            validate_params(&s, &one("count", ParamValue::Bool(true))),
            Err("回数: 整数で指定してください。".to_string())
        );
        assert_eq!(
            validate_params(&s, &one("count", ParamValue::Text("3".into()))),
            Err("回数: 整数で指定してください。".to_string())
        );
        assert_eq!(
            validate_params(&s, &one("n2", ParamValue::Int(3))),
            Err("数2: 5.0 以上で指定してください。".to_string())
        );
        assert_eq!(
            validate_params(&s, &one("n2", ParamValue::Int(11))),
            Err("数2: 10.0 以下で指定してください。".to_string())
        );
        assert!(validate_params(&s, &one("n2", ParamValue::Int(7))).is_ok());
        assert!(validate_params(&s, &one("mode", ParamValue::Text("easy".into()))).is_ok());
        assert_eq!(
            validate_params(&s, &one("mode", ParamValue::Text("x".into()))),
            Err("モード: 選択肢の中から指定してください。".to_string())
        );
        assert!(validate_params(&s, &one("word", ParamValue::Text("hi".into()))).is_ok());
        assert!(validate_params(&s, &one("target", ParamValue::Int(123))).is_ok());
        assert_eq!(
            validate_params(&s, &one("target", ParamValue::Text("123".into()))),
            Err("対象: ID（整数）で指定してください。".to_string())
        );
        assert_eq!(
            validate_params(&s, &one("unknown", ParamValue::Int(1))),
            Err("テスト: 未知のパラメータです: unknown".to_string())
        );
        assert_eq!(validate_params(&s, &[]), Ok(Vec::new()));
        // number 型は int も受けて float 化する（Python 版どおり）。
        let mut s2 = spec("general:test2", "テスト2", &["palette"]);
        s2.params = vec![param("ratio", "割合", "number")];
        assert_eq!(
            validate_params(&s2, &one("ratio", ParamValue::Int(2))),
            Ok(one("ratio", ParamValue::Number(2.0)))
        );
    }
}
