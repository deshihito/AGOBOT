//! 複数ファイルで共用するユーザ向け定型文の単一の置き場。
//! 元: core/support/messages.py
//!
//! 文言は core/locales の翻訳キー（文字列そのもの）なので、内容を
//! 変えると翻訳が追随しなくなる。原本の定数をそのまま転記する。
//! FAILED は core/support/emojis.py のアプリ絵文字。

/// 失敗系文面の先頭に付く FAILED 絵文字（core/support/emojis.py）。
pub const FAILED: &str = "<:failed:1490986584676368535>";

// ---------------------------------------------------------------- VC 系

/// VC に参加していない状態で VC 前提の機能を実行したときのエラー。
pub const VOICE_NOT_JOINED: &str =
    "<:failed:1490986584676368535> ボイスチャンネルに参加してから実行してください。";

/// インフラ未設定など、利用者側では直せない理由で機能が使えないときの定型。
pub const FEATURE_UNAVAILABLE_CONTACT: &str =
    "この機能は現在利用できません。Botの運営に連絡してください。";

/// GVC ルーム不存在文の統一形。
pub fn room_not_found(room_name: &str) -> String {
    format!("ルーム **{room_name}** は存在しません。")
}

/// 「現在〜は実行されていません。」の統一形。
pub fn not_running(feature: &str) -> String {
    format!("現在{feature}は実行されていません。")
}

/// 音楽操作の同一 VC チェック文。
pub const MUSIC_VC_REQUIRED: &str =
    "この操作は、Bot が接続しているボイスチャンネルに参加しているメンバーだけが行えます。";

/// ボイス接続に失敗したときの文（末尾に例外をコード表記で付ける）。
pub fn voice_connection_failed(error: &str) -> String {
    format!("{FAILED} ボイス接続に失敗しました: `{error}`")
}

// ---------------------------------------------------------------- 募集文

/// パーティーゲームの参加募集の締切文。後ろに人数範囲などの括弧書きが
/// 続く使い方が前提で、括弧は含まない。
pub fn recruit_join_prompt(seconds: i64) -> String {
    format!("募集時間: {seconds}秒")
}

// ------------------------------------------------------- サーバーアシスト

/// 保存済みのロールが Bot に扱えない位置にあるときのエラー。
pub const ROLE_HIERARCHY_ALREADY_SET: &str =
    "ロールの管理権限、または自分より上のロールが設定されています。";

/// 扱えない位置のロールを設定しようとしたときのエラー。
pub const ROLE_HIERARCHY_CANNOT_SET: &str =
    "ロールの管理権限、または自分より上のロールを設定しようとしています。";

// ---------------------------------------------------------------- マネーパネル系

pub const MONEY_PANEL_NOT_LOADED: &str =
    "マネーパネルが読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

// ---------------------------------------------------------------- 市場系

pub const MARKET_NOT_LOADED: &str =
    "市場機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// 売買モーダルの入力が解釈できないときのエラー。
pub const MARKET_INVALID_AMOUNT: &str = "数量が正しくありません。半角数字で入力してください。";

/// 売買が成立しなかったときの文（理由をそのまま続ける）。
pub fn market_trade_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

// ---------------------------------------------------------------- アイテム系

pub const ITEMS_NOT_LOADED: &str =
    "アイテム機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// アイテム操作モーダルの入力が解釈できないときのエラー。
pub const ITEM_INVALID_INPUT: &str =
    "入力が正しくありません。アイテム名と数量（半角数字）を確認してください。";

/// アイテム名が定義にないときのエラー。
pub const ITEM_NOT_FOUND: &str =
    "そのアイテムは存在しません。アイテムパネルで名前を確認してください。";

/// アイテム操作が成立しなかったときの文（理由をそのまま続ける）。
pub fn item_action_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

// ---------------------------------------------------------------- 合成・工房系

pub const WORKSHOP_NOT_LOADED: &str =
    "工房機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// 合成が成立しなかったときの文（理由をそのまま続ける）。
pub fn craft_action_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

/// 工房の操作が成立しなかったときの文（理由をそのまま続ける）。
pub fn workshop_action_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

// ---------------------------------------------------------------- 循環系

pub const CIRCULATION_NOT_LOADED: &str =
    "採掘・宝くじ・盗みの機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// 採掘・宝くじ・盗みの操作が成立しなかったときの文。
pub fn circulation_action_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

// ---------------------------------------------------------------- ギャンブル系

pub const GAMBLING_NOT_LOADED: &str =
    "ギャンブル機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// ギャンブルの金額入力が解釈できないときのエラー。
pub const GAMBLING_INVALID_AMOUNT: &str = "入力が正しくありません。半角数字で入力してください。";

/// ギャンブルの操作が成立しなかったときの文。
pub fn gambling_action_failed(reason: &str) -> String {
    format!("{FAILED} {reason}")
}

// ------------------------------------------------------- 共用エラー文

/// コイン更新そのものが失敗したときの文。
pub const COIN_UPDATE_FAILED_RETRY: &str =
    "コインの更新に失敗しました。時間をおいて再試行してください。";

/// コイン更新が失敗したが残高は変わっていないことを保証する文。
pub const COIN_UPDATE_FAILED_UNCHANGED: &str =
    "コインの更新に失敗しました。残高は変わっていません。";

/// 汎用の実行時エラー。
pub const ACTION_FAILED_RETRY: &str =
    "実行中にエラーが発生しました。時間をおいて再試行してください。";

/// 購入処理中のエラー。
pub const PURCHASE_FAILED_RETRY: &str =
    "購入中にエラーが発生しました。時間をおいて再試行してください。";

/// 設定保存が失敗したときの文。
pub const SETTINGS_UPDATE_FAILED: &str =
    "設定の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";
pub const DESTINATION_UPDATE_FAILED: &str =
    "送信先の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";
pub const MANAGE_GUILD_REQUIRED: &str = "この設定にはサーバー管理権限が必要です。";
pub const ASSIST_MANAGE_REQUIRED: &str = "この設定には「サーバーの管理」権限が必要です。";
pub const CALLBACK_ERROR: &str =
    "処理中にエラーが発生しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

/// 受け取り処理が失敗したときの文。
pub const CLAIM_FAILED_RETRY: &str = "受け取りに失敗しました。時間をおいて再試行してください。";

/// 未読込文の統一形。個別定数が無い機能はこちらを使う。
pub fn feature_not_loaded(feature: &str) -> String {
    format!(
        "{feature}が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。"
    )
}

pub const PAY_MIN_AMOUNT: &str = "1コイン以上を指定してください。";
pub const PAY_TO_SELF: &str = "自分自身に送金することはできません。";
pub const PAY_TO_BOT: &str = "Bot には送金できません。";

/// 返金まで失敗したときの文（理由の後に続けて使う）。
pub const REFUND_FAILED_CONTACT: &str = "返金に失敗しました。Botの運営に連絡してください。";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_originals() {
        // オラクル messages（core/support/messages.py の定数一式）
        assert_eq!(
            VOICE_NOT_JOINED,
            "<:failed:1490986584676368535> ボイスチャンネルに参加してから実行してください。"
        );
        assert_eq!(
            FEATURE_UNAVAILABLE_CONTACT,
            "この機能は現在利用できません。Botの運営に連絡してください。"
        );
        assert_eq!(
            MUSIC_VC_REQUIRED,
            "この操作は、Bot が接続しているボイスチャンネルに参加しているメンバーだけが行えます。"
        );
        assert_eq!(
            ROLE_HIERARCHY_ALREADY_SET,
            "ロールの管理権限、または自分より上のロールが設定されています。"
        );
        assert_eq!(
            ROLE_HIERARCHY_CANNOT_SET,
            "ロールの管理権限、または自分より上のロールを設定しようとしています。"
        );
        assert_eq!(MONEY_PANEL_NOT_LOADED, "マネーパネルが読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(MARKET_NOT_LOADED, "市場機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(
            MARKET_INVALID_AMOUNT,
            "数量が正しくありません。半角数字で入力してください。"
        );
        assert_eq!(ITEMS_NOT_LOADED, "アイテム機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(
            ITEM_INVALID_INPUT,
            "入力が正しくありません。アイテム名と数量（半角数字）を確認してください。"
        );
        assert_eq!(
            ITEM_NOT_FOUND,
            "そのアイテムは存在しません。アイテムパネルで名前を確認してください。"
        );
        assert_eq!(WORKSHOP_NOT_LOADED, "工房機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(CIRCULATION_NOT_LOADED, "採掘・宝くじ・盗みの機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(GAMBLING_NOT_LOADED, "ギャンブル機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(
            GAMBLING_INVALID_AMOUNT,
            "入力が正しくありません。半角数字で入力してください。"
        );
        assert_eq!(
            COIN_UPDATE_FAILED_RETRY,
            "コインの更新に失敗しました。時間をおいて再試行してください。"
        );
        assert_eq!(
            COIN_UPDATE_FAILED_UNCHANGED,
            "コインの更新に失敗しました。残高は変わっていません。"
        );
        assert_eq!(
            ACTION_FAILED_RETRY,
            "実行中にエラーが発生しました。時間をおいて再試行してください。"
        );
        assert_eq!(
            PURCHASE_FAILED_RETRY,
            "購入中にエラーが発生しました。時間をおいて再試行してください。"
        );
        assert_eq!(SETTINGS_UPDATE_FAILED, "設定の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(DESTINATION_UPDATE_FAILED, "送信先の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(
            MANAGE_GUILD_REQUIRED,
            "この設定にはサーバー管理権限が必要です。"
        );
        assert_eq!(
            ASSIST_MANAGE_REQUIRED,
            "この設定には「サーバーの管理」権限が必要です。"
        );
        assert_eq!(CALLBACK_ERROR, "処理中にエラーが発生しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。");
        assert_eq!(
            CLAIM_FAILED_RETRY,
            "受け取りに失敗しました。時間をおいて再試行してください。"
        );
        assert_eq!(PAY_MIN_AMOUNT, "1コイン以上を指定してください。");
        assert_eq!(PAY_TO_SELF, "自分自身に送金することはできません。");
        assert_eq!(PAY_TO_BOT, "Bot には送金できません。");
        assert_eq!(
            REFUND_FAILED_CONTACT,
            "返金に失敗しました。Botの運営に連絡してください。"
        );
    }

    #[test]
    fn function_messages() {
        // オラクル msg_funcs
        assert_eq!(room_not_found("room1"), "ルーム **room1** は存在しません。");
        assert_eq!(
            not_running("カラオケ"),
            "現在カラオケは実行されていません。"
        );
        assert_eq!(
            voice_connection_failed("err!"),
            "<:failed:1490986584676368535> ボイス接続に失敗しました: `err!`"
        );
        assert_eq!(recruit_join_prompt(60), "募集時間: 60秒");
        assert_eq!(
            market_trade_failed("理由X"),
            "<:failed:1490986584676368535> 理由X"
        );
        assert_eq!(
            item_action_failed("理由X"),
            "<:failed:1490986584676368535> 理由X"
        );
        assert_eq!(
            feature_not_loaded("○○機能"),
            "○○機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。"
        );
    }
}
