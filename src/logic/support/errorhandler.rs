//! コマンドエラーの分類と利用者向け文面。
//! 元: core/support/errorhandler/cog.py（classify / _permissions_text /
//! unexpected_message / is_unknown_interaction）
//!
//! 権限名の日本語ラベルは core/help/help/command_catalog.py の
//! PERMISSION_LABELS（permission_label）。
//! 対象外: エラーの送信・ログ記録・ローカルハンドラーの有無判定
//! （Discord オブジェクトの introspection が必要な部分）。
//!
//! Python 版との差分:
//! - discord.py の例外階層は ErrorKind の列挙で受ける。プレフィックス側と
//!   スラッシュ側で同種の例外は同じ kind に寄せてある（原本も isinstance
//!   の組で同一文面に振り分ける）。
//! - エラー ID の生成（uuid）は配線側の責務。

/// 失敗系文面の先頭に付く FAILED 絵文字（core/support/emojis.py）。
pub const FAILED: &str = "<:failed:1490986584676368535>";

/// Discord の応答期限切れエラーコード（Unknown interaction）。
pub const UNKNOWN_INTERACTION_CODE: i64 = 10062;

/// classify が扱うエラーの種別（discord.py の例外階層を写したもの）。
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorKind {
    CommandNotFound,
    NotOwner,
    /// NotFound(code) — 10062 のときだけ期限切れとして無反応になる。
    NotFound(i64),
    CommandOnCooldown {
        retry_after: f64,
    },
    MaxConcurrencyReached,
    MissingPermissions(Vec<String>),
    BotMissingPermissions(Vec<String>),
    MissingRole,
    NoPrivateMessage,
    PrivateMessageOnly,
    DisabledCommand,
    MissingRequiredArgument {
        param_name: String,
    },
    MissingRequiredAttachment,
    TooManyArguments,
    /// BadArgument / BadUnionArgument / BadLiteralArgument /
    /// ArgumentParsingError / TransformerError の組。
    BadArgument,
    UserInputError,
    CheckFailure,
    /// 呼び出し中エラー等のラッパー（中身で判定し直す）。
    InvokeError(Box<ErrorKind>),
    /// 上記のどれでもないもの。
    Other,
}

/// _unwrap: 呼び出し中に起きた例外は中身を取り出す。
pub fn unwrap_error(error: &ErrorKind) -> &ErrorKind {
    match error {
        ErrorKind::InvokeError(inner) => unwrap_error(inner),
        other => other,
    }
}

/// is_unknown_interaction: 応答期限切れ（10062）かどうか。
pub fn is_unknown_interaction(error: &ErrorKind) -> bool {
    matches!(unwrap_error(error), ErrorKind::NotFound(code) if *code == UNKNOWN_INTERACTION_CODE)
}

/// permission_label: 権限名の日本語ラベル（無い名前はそのまま返す）。
pub fn permission_label(name: &str) -> &str {
    match name {
        "administrator" => "管理者",
        "manage_guild" => "サーバー管理",
        "manage_channels" => "チャンネルの管理",
        "manage_messages" => "メッセージの管理",
        "manage_roles" => "ロールの管理",
        "manage_webhooks" => "ウェブフックの管理",
        "moderate_members" => "メンバーをタイムアウト",
        "kick_members" => "メンバーをキック",
        "ban_members" => "メンバーをBAN",
        "view_channel" => "チャンネルを見る",
        "send_messages" => "メッセージの送信",
        "embed_links" => "埋め込みリンク",
        "attach_files" => "ファイルの添付",
        "add_reactions" => "リアクションの追加",
        "read_message_history" => "メッセージ履歴を読む",
        "connect" => "ボイスチャンネルに接続",
        "speak" => "ボイスチャンネルで発言",
        "owner" => "Bot の持ち主",
        "bot_admin" => "Bot の管理者",
        other => other,
    }
}

/// _permissions_text: ラベルを「、」でつなぐ（空なら「不明」）。
pub fn permissions_text(names: &[String]) -> String {
    let joined = names
        .iter()
        .map(|name| permission_label(name))
        .collect::<Vec<_>>()
        .join("、");
    if joined.is_empty() {
        "不明".to_string()
    } else {
        joined
    }
}

fn with_usage(text: String, usage: Option<&str>) -> String {
    match usage {
        Some(usage) => format!("{text}\n使い方: `{usage}`"),
        None => text,
    }
}

/// classify: エラーを (利用者に見せる文, 想定外か) に分ける。
/// 文が None のときは何も返さない。
pub fn classify(error: &ErrorKind, usage: Option<&str>) -> (Option<String>, bool) {
    let error = unwrap_error(error);
    match error {
        // 反応しない
        ErrorKind::CommandNotFound => (None, false),
        _ if is_unknown_interaction(error) => (None, false),
        ErrorKind::NotOwner => (None, false),
        ErrorKind::CommandOnCooldown { retry_after } => (
            Some(format!(
                "{FAILED} 少し待ってからもう一度試してください（あと {retry_after:.1} 秒）。"
            )),
            false,
        ),
        ErrorKind::MaxConcurrencyReached => (
            Some(format!(
                "{FAILED} いまはこのコマンドを同時に実行できる上限に達しています。少し待ってから試してください。"
            )),
            false,
        ),
        ErrorKind::MissingPermissions(names) => (
            Some(format!(
                "{FAILED} このコマンドを使うには次の権限が必要です: {}",
                permissions_text(names)
            )),
            false,
        ),
        ErrorKind::BotMissingPermissions(names) => (
            Some(format!(
                "{FAILED} Bot に次の権限がないため実行できません: {}",
                permissions_text(names)
            )),
            false,
        ),
        ErrorKind::MissingRole => (
            Some(format!(
                "{FAILED} このコマンドを使うのに必要なロールがありません。"
            )),
            false,
        ),
        ErrorKind::NoPrivateMessage => (
            Some("🏠 このコマンドはサーバーの中で使ってください（DM では使えません）。".to_string()),
            false,
        ),
        ErrorKind::PrivateMessageOnly => (
            Some("✉️ このコマンドは DM で使ってください。".to_string()),
            false,
        ),
        ErrorKind::DisabledCommand => (
            Some(format!("{FAILED} このコマンドはいま使えません。")),
            false,
        ),
        ErrorKind::MissingRequiredArgument { param_name } => (
            Some(with_usage(
                format!("{FAILED} `{param_name}` が足りません。"),
                usage,
            )),
            false,
        ),
        ErrorKind::MissingRequiredAttachment => (
            Some(with_usage(
                format!("{FAILED} ファイルを添付してください。"),
                usage,
            )),
            false,
        ),
        ErrorKind::TooManyArguments => (
            Some(with_usage(format!("{FAILED} 引数が多すぎます。"), usage)),
            false,
        ),
        ErrorKind::BadArgument => (
            Some(with_usage(
                format!("{FAILED} 引数の形が正しくありません。"),
                usage,
            )),
            false,
        ),
        ErrorKind::UserInputError => (
            Some(with_usage(
                format!("{FAILED} コマンドの書き方が正しくありません。"),
                usage,
            )),
            false,
        ),
        ErrorKind::CheckFailure => (
            Some(format!(
                "{FAILED} このコマンドを実行できる条件を満たしていません。"
            )),
            false,
        ),
        ErrorKind::NotFound(_) | ErrorKind::InvokeError(_) | ErrorKind::Other => (None, true),
    }
}

/// unexpected_message: 想定外エラーの利用者向け文（エラー ID 付き）。
pub fn unexpected_message(error_id: &str) -> String {
    format!(
        "{FAILED} 予期しないエラーが起きました。管理者に伝えるときはエラーID `{error_id}` を添えてください。"
    )
}

/// prefix_usage: プレフィックスコマンドの使い方。
/// command_meta の usage があればそれ、無ければ "prefix + 名前 + signature"。
/// meta_usage は COMMAND_META[f"!{qualified_name}"]["usage"] の解決結果。
pub fn prefix_usage(
    qualified_name: &str,
    signature: &str,
    meta_usage: Option<&str>,
    prefix: &str,
) -> String {
    if let Some(usage) = meta_usage {
        if !usage.is_empty() {
            return usage.to_string();
        }
    }
    let base = format!("{prefix}{qualified_name}");
    if signature.is_empty() {
        base
    } else {
        format!("{base} {signature}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn silent_and_unexpected() {
        // オラクル: コマンド不存在・期限切れ・オーナー専用は無反応、
        // それ以外は想定外として (None, true)
        assert_eq!(classify(&ErrorKind::CommandNotFound, None), (None, false));
        assert_eq!(classify(&ErrorKind::NotFound(10062), None), (None, false));
        assert_eq!(classify(&ErrorKind::NotOwner, None), (None, false));
        assert_eq!(classify(&ErrorKind::Other, None), (None, true));
        assert_eq!(classify(&ErrorKind::NotFound(10008), None), (None, true));
        assert!(is_unknown_interaction(&ErrorKind::InvokeError(Box::new(
            ErrorKind::NotFound(10062)
        ))));
        assert!(!is_unknown_interaction(&ErrorKind::NotFound(0)));
    }

    #[test]
    fn known_messages() {
        // オラクル eh_*（FAILED は <:failed:1490986584676368535>）
        assert_eq!(
            classify(&ErrorKind::CommandOnCooldown { retry_after: 3.26 }, None),
            (
                Some(format!(
                    "{FAILED} 少し待ってからもう一度試してください（あと 3.3 秒）。"
                )),
                false
            )
        );
        assert_eq!(
            classify(&ErrorKind::NoPrivateMessage, None).0.as_deref(),
            Some("🏠 このコマンドはサーバーの中で使ってください（DM では使えません）。")
        );
        assert_eq!(
            classify(&ErrorKind::PrivateMessageOnly, None).0.as_deref(),
            Some("✉️ このコマンドは DM で使ってください。")
        );
        assert_eq!(
            classify(&ErrorKind::DisabledCommand, None).0.as_deref(),
            Some("<:failed:1490986584676368535> このコマンドはいま使えません。")
        );
        assert_eq!(
            classify(&ErrorKind::MaxConcurrencyReached, None).0.as_deref(),
            Some("<:failed:1490986584676368535> いまはこのコマンドを同時に実行できる上限に達しています。少し待ってから試してください。")
        );
        assert_eq!(
            classify(&ErrorKind::CheckFailure, None).0.as_deref(),
            Some("<:failed:1490986584676368535> このコマンドを実行できる条件を満たしていません。")
        );
        assert_eq!(
            classify(&ErrorKind::MissingRole, None).0.as_deref(),
            Some("<:failed:1490986584676368535> このコマンドを使うのに必要なロールがありません。")
        );
    }

    #[test]
    fn permission_messages() {
        // オラクル eh_missingperm / eh_botmissing / eh_perms
        assert_eq!(
            permissions_text(&strings(&["manage_guild", "ban_members"])),
            "サーバー管理、メンバーをBAN"
        );
        assert_eq!(permissions_text(&[]), "不明");
        assert_eq!(permission_label("unknown_perm"), "unknown_perm");
        assert_eq!(
            classify(
                &ErrorKind::MissingPermissions(strings(&["manage_guild", "ban_members"])),
                None
            )
            .0
            .as_deref(),
            Some("<:failed:1490986584676368535> このコマンドを使うには次の権限が必要です: サーバー管理、メンバーをBAN")
        );
        assert_eq!(
            classify(
                &ErrorKind::BotMissingPermissions(strings(&["send_messages"])),
                None
            )
            .0
            .as_deref(),
            Some("<:failed:1490986584676368535> Bot に次の権限がないため実行できません: メッセージの送信")
        );
    }

    #[test]
    fn argument_messages_with_usage() {
        // オラクル eh_userinput / eh_missingarg / eh_toomany / eh_badarg
        assert_eq!(
            classify(&ErrorKind::UserInputError, Some("!test [arg]"))
                .0
                .as_deref(),
            Some("<:failed:1490986584676368535> コマンドの書き方が正しくありません。\n使い方: `!test [arg]`")
        );
        assert_eq!(
            classify(
                &ErrorKind::MissingRequiredArgument {
                    param_name: "thing".into()
                },
                Some("!test")
            )
            .0
            .as_deref(),
            Some("<:failed:1490986584676368535> `thing` が足りません。\n使い方: `!test`")
        );
        assert_eq!(
            classify(&ErrorKind::TooManyArguments, None).0.as_deref(),
            Some("<:failed:1490986584676368535> 引数が多すぎます。")
        );
        assert_eq!(
            classify(&ErrorKind::BadArgument, None).0.as_deref(),
            Some("<:failed:1490986584676368535> 引数の形が正しくありません。")
        );
        assert_eq!(
            classify(&ErrorKind::MissingRequiredAttachment, Some("!up"))
                .0
                .as_deref(),
            Some("<:failed:1490986584676368535> ファイルを添付してください。\n使い方: `!up`")
        );
    }

    #[test]
    fn usage_and_unexpected_text() {
        // オラクル eh_usage_meta / eh_unexpected
        assert_eq!(
            prefix_usage("test cmd", "[arg]", None, "!"),
            "!test cmd [arg]"
        );
        assert_eq!(
            prefix_usage("test cmd", "[arg]", Some("!test 特別な使い方"), "!"),
            "!test 特別な使い方"
        );
        assert_eq!(prefix_usage("test", "", None, "!"), "!test");
        assert_eq!(
            unexpected_message("abcd1234"),
            "<:failed:1490986584676368535> 予期しないエラーが起きました。管理者に伝えるときはエラーID `abcd1234` を添えてください。"
        );
    }
}
