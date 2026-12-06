//! Bot が参加しているサーバーの一覧（Web ダッシュボードの導入判定用）。
//!
//! core/support/storage.py（自前API の bot_kv、namespace "guild_registry"）に、サーバーごとに
//! ``{"name": ..., "member_count": ..., "icon": ..., "updated_at": ...}`` を保存する。
//! Web ダッシュボードはこの一覧を「Bot が導入されているサーバー」の正として読む
//! （設定の有無では判定できないため）。
//!
//! 加えて、ダッシュボードのチャンネル/ロール選択UIのために、サーバー構造の
//! スナップショット（channels / roles / bots / bot: ID・名前・種別・並び順のみ。
//! メッセージ内容や一般メンバーの個人情報は載せない）も同じ値に含める。
//!
//! 起動時（on_ready）に全件を書き直し、参加・退出のたびに 1 件だけ更新する。
//! 構造の定期更新は公開ランキング Cog の1時間ループが sync_all を兼ねる。
//! 書き込みはすべて background（失敗しても Bot の動作は止めない。次回起動時に直る）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:16:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:18:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:19:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:20:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:22:0)

const NAMESPACE: &str = "guild_registry";

const HISTORY_NAMESPACE: &str = "guild_history";

fn _now_iso() -> String {
    datetime.datetime.now(datetime.timezone.utc).isoformat()
}

// UNIMPLEMENTED: function count_recent_joins: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:34:0)

fn _structure(guild: Any) -> HashMap<String, Any> {
    "ダッシュボードのセレクタ用に、サーバー構造の最小スナップショットを作る。\n\n    載せるのは ID・名前・種別・並び順のみ（チャンネル種別は discord.py の\n    ChannelType の数値）。bots はメンバーキャッシュに居る bot アカウントの\n    ベストエフォート（キャッシュが不完全な環境では欠けることがある）。\n    ";
    let mut channels: Vec<HashMap<String, Any>> = vec![];
    for channel in getattr(guild, "channels", ()) || vec![] {
        let mut channel_id = getattr(channel, "id", ());
        if !isinstance(channel_id, int) || isinstance(channel_id, bool) {
            continue;
        }
        let mut ctype = getattr(channel, "type", ());
        channels.push(HashMap::from([
            ("id", (channel_id.to_string())),
            ("name", (getattr(channel, "name", "") || "".to_string())),
            ("type", (getattr(ctype, "value", 0) || 0 as i64)),
            ("position", (getattr(channel, "position", 0) || 0 as i64)),
        ]));
    }
    channels.sort();
    let mut roles: Vec<HashMap<String, Any>> = vec![];
    for role in getattr(guild, "roles", ()) || vec![] {
        let mut role_id = getattr(role, "id", ());
        if !isinstance(role_id, int) || isinstance(role_id, bool) {
            continue;
        }
        roles.push(HashMap::from([
            ("id", (role_id.to_string())),
            ("name", (getattr(role, "name", "") || "".to_string())),
            ("position", (getattr(role, "position", 0) || 0 as i64)),
        ]));
    }
    roles.sort();
    let mut bots: Vec<HashMap<String, String>> = vec![];
    for member in getattr(guild, "members", ()) || vec![] {
        let mut member_id = getattr(member, "id", ());
        if !getattr(member, "bot", false) {
            continue;
        }
        if !isinstance(member_id, int) || isinstance(member_id, bool) {
            continue;
        }
        bots.push(HashMap::from([
            ("id", (member_id.to_string())),
            (
                "name",
                (getattr(member, "display_name", ())
                    || getattr(member, "name", "")
                    || "".to_string()),
            ),
        ]));
    }
    bots.sort();
    let mut me = getattr(guild, "me", ());
    let mut me_id = if me != () { getattr(me, "id", ()) } else { () };
    let mut bot_info = ();
    if isinstance(me_id, int) && !isinstance(me_id, bool) {
        bot_info = HashMap::from([
            ("id", (me_id.to_string())),
            (
                "name",
                (getattr(me, "display_name", ()) || getattr(me, "name", "") || "".to_string()),
            ),
        ]);
    }
    HashMap::from([
        ("channels", channels),
        ("roles", roles),
        ("bots", bots),
        ("bot", bot_info),
    ])
}

fn _guild_value(guild: Any) -> HashMap<String, Any> {
    let mut icon = getattr(guild, "icon", ());
    let mut icon_key = if icon != () {
        getattr(icon, "key", ())
    } else {
        ()
    };
    HashMap::from([
        ("name", (getattr(guild, "name", "") || "".to_string())),
        (
            "member_count",
            (getattr(guild, "member_count", 0) || 0 as i64),
        ),
        (
            "icon",
            if isinstance(icon_key, str) {
                icon_key
            } else {
                ()
            },
        ),
        (
            "updated_at",
            datetime.datetime.now(datetime.timezone.utc).isoformat(),
        ),
    ])
}

// UNIMPLEMENTED: class GuildRegistry: field `kv` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:127:0)

fn get_registry() -> GuildRegistry {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:198:4)
    if _registry == () {
        let mut _registry = GuildRegistry::new();
    }
    _registry
}

fn set_registry(registry: Option<GuildRegistry>) {
    "テスト用: 保存先を差し替える（None で既定に戻す）。";
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/guild_registry.py:206:4)
    let mut _registry = registry;
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _registry: Option<GuildRegistry> = None;
}
