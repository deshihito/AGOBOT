//! 個人オプトアウト設定（される側の拒否）の解釈。
//! 元: core/general/optout.py
//!
//! 「自分の発言を対象にしないでほしい」というユーザー単位の設定。
//! KVStore への実保存は対象外で、生データの解釈と更新計画だけを
//! 移植する（MIQ の引用拒否は MIQ 設定 prefs の refuse が正で、
//! ここには含めない）。

/// KVStore の名前空間（原本 OPTOUT_NAMESPACE）。
pub const OPTOUT_NAMESPACE: &str = "optout_preferences";

/// 対象機能のキー。
pub const FEATURE_COMMENTGACHA: &str = "commentgacha";
pub const FEATURE_IMAKITA: &str = "imakita";

/// 対象機能の一覧（原本 FEATURES、順序も原本どおり）。
pub const FEATURES: [&str; 2] = [FEATURE_COMMENTGACHA, FEATURE_IMAKITA];

/// 機能キーの表示ラベル（原本 FEATURE_LABELS）。未知のキーは None。
pub fn feature_label(feature: &str) -> Option<&'static str> {
    match feature {
        FEATURE_COMMENTGACHA => Some("コメントガチャで掘り返さない"),
        FEATURE_IMAKITA => Some("今北産業の要約に使わない"),
        _ => None,
    }
}

/// 生の保存値（`raw.get(feature) is True` の判定再現用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawFlag {
    True,
    False,
    Other,
    Missing,
}

/// そのユーザーのオプトアウト状態（未設定は全て False＝対象になる）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptOuts {
    pub commentgacha: bool,
    pub imakita: bool,
}

impl OptOuts {
    pub fn get(&self, feature: &str) -> bool {
        match feature {
            FEATURE_COMMENTGACHA => self.commentgacha,
            FEATURE_IMAKITA => self.imakita,
            _ => false,
        }
    }
    pub fn any(&self) -> bool {
        self.commentgacha || self.imakita
    }
}

/// 生データから状態を解釈する（Python 版 get_optouts）。
/// 値が真値の True のときだけ True（1 や "true" は対象外）。
pub fn get_optouts(raw: &[(String, RawFlag)]) -> OptOuts {
    let lookup = |feature: &str| {
        raw.iter()
            .find(|(key, _)| key == feature)
            .map(|(_, value)| *value)
            .unwrap_or(RawFlag::Missing)
    };
    OptOuts {
        commentgacha: lookup(FEATURE_COMMENTGACHA) == RawFlag::True,
        imakita: lookup(FEATURE_IMAKITA) == RawFlag::True,
    }
}

/// そのユーザーが feature の対象から外れているか（Python 版
/// is_opted_out）。ユーザーが None、または未知の feature は False。
pub fn is_opted_out(user_id: Option<i64>, feature: &str, raw: &[(String, RawFlag)]) -> bool {
    if user_id.is_none() || !FEATURES.contains(&feature) {
        return false;
    }
    get_optouts(raw).get(feature)
}

/// set_optout の保存計画。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetPlan {
    /// 値一式を保存する。
    Store(OptOuts),
    /// 全て既定（False）なので記録を消す（delete を持たないストアでは
    /// 値一式の保存にフォールバックする。原本の分岐どおり）。
    DeleteOrStore(OptOuts),
}

/// オプトアウトを1件更新する計画（Python 版 set_optout の計算部）。
/// 未知の feature は Err（原本の ValueError 文言）。
pub fn plan_set_optout(
    current_raw: &[(String, RawFlag)],
    feature: &str,
    value: bool,
) -> Result<SetPlan, String> {
    if !FEATURES.contains(&feature) {
        return Err(format!("未知のオプトアウト対象です: {feature}"));
    }
    let mut values = get_optouts(current_raw);
    match feature {
        FEATURE_COMMENTGACHA => values.commentgacha = value,
        FEATURE_IMAKITA => values.imakita = value,
        _ => unreachable!(),
    }
    if values.any() {
        Ok(SetPlan::Store(values))
    } else {
        Ok(SetPlan::DeleteOrStore(values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_optouts_requires_true() {
        let raw = vec![
            (FEATURE_COMMENTGACHA.to_string(), RawFlag::True),
            (FEATURE_IMAKITA.to_string(), RawFlag::Other), // 1 や文字列は True 扱いしない
        ];
        let state = get_optouts(&raw);
        assert!(state.commentgacha);
        assert!(!state.imakita);
        assert_eq!(get_optouts(&[]), OptOuts::default());
        assert_eq!(
            feature_label(FEATURE_IMAKITA),
            Some("今北産業の要約に使わない")
        );
        assert_eq!(feature_label("miq"), None);
        assert_eq!(OPTOUT_NAMESPACE, "optout_preferences");
    }

    #[test]
    fn is_opted_out_guards() {
        let raw = vec![(FEATURE_IMAKITA.to_string(), RawFlag::True)];
        assert!(is_opted_out(Some(1), FEATURE_IMAKITA, &raw));
        assert!(!is_opted_out(None, FEATURE_IMAKITA, &raw));
        assert!(!is_opted_out(Some(1), "unknown", &raw));
        assert!(!is_opted_out(Some(1), FEATURE_COMMENTGACHA, &raw));
    }

    #[test]
    fn plan_set_optout_branches() {
        // 1件でも True が残れば保存。
        let plan = plan_set_optout(&[], FEATURE_COMMENTGACHA, true).unwrap();
        assert_eq!(
            plan,
            SetPlan::Store(OptOuts {
                commentgacha: true,
                imakita: false
            })
        );
        // 既存の True を保ったまま別件を立てる。
        let raw = vec![(FEATURE_IMAKITA.to_string(), RawFlag::True)];
        let plan = plan_set_optout(&raw, FEATURE_COMMENTGACHA, true).unwrap();
        assert_eq!(
            plan,
            SetPlan::Store(OptOuts {
                commentgacha: true,
                imakita: true
            })
        );
        // 全て False に戻すと削除計画。
        let plan = plan_set_optout(&raw, FEATURE_IMAKITA, false).unwrap();
        assert_eq!(plan, SetPlan::DeleteOrStore(OptOuts::default()));
        // 未知の feature はエラー。
        assert_eq!(
            plan_set_optout(&[], "miq", true),
            Err("未知のオプトアウト対象です: miq".to_string())
        );
    }
}
