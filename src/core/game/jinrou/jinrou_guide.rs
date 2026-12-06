//! 人狼ゲームの初心者ガイド（役職ごとの説明と、フェーズの「？」ボタンの説明）。
//!
//! 文章は cogs/jinrou.py の役職定義（HELP_ROLES）から組み立てる。HELP_ROLES に役職を足せば
//! ガイドも自動で出る。下の表に載っていない役職には、陣営から作った汎用の説明を使う。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:6:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:8:0)

// UNIMPLEMENTED: import urllib.parse (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:11:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:13:0)

const ROLE_GUIDE_BASE_URL: &str = "https://agobot.app/jinrou/roles";

const ROLE_URL_USE_SLUG: bool = true;

const WIN_OVERRIDES: &[(&str, &str)] = &[
    (
        "ハゲ",
        "投票で追放されたら、あなたの勝ち。陣営の勝敗には含まれません。",
    ),
    (
        "コウモリむに",
        "最後まで生き残れば、どちらの陣営が勝っても追加で勝ち。追放では勝てません。",
    ),
    (
        "ワンころ",
        "飼い主が生きていれば村人陣営と一緒に勝ちます。飼い主が死ぬかいないと人狼側になります。",
    ),
];

const NIGHT_TODO: &[(&str, &str)] = &[
    (
        "人狼",
        "「夜のアクション」から、襲う相手を 1 人選びます。仲間と相談しましょう。",
    ),
    (
        "デカ狼",
        "「夜のアクション」から、襲う相手を 1 人選びます。仲間と相談しましょう。",
    ),
    ("ヤンデレ", "「夜のアクション」から対象を 1 人選びます。"),
    (
        "占い師",
        "「夜のアクション」から占う相手を 1 人選びます。白か黒かが分かります。",
    ),
    (
        "大霊媒師",
        "「夜のアクション」から死者を 1 人選ぶと、役職まで分かります（死者がいなければ待機）。",
    ),
    (
        "騎士",
        "「夜のアクション」から守る相手を 1 人選びます（自分は守れません）。",
    ),
    (
        "罠師",
        "「夜のアクション」から守る相手を 1 人選びます。そこを襲った狼を返り討ちにします。",
    ),
    (
        "マサイ族",
        "「夜のアクション」から観察する相手を 1 人選びます。",
    ),
    (
        "陽キャ",
        "「夜のアクション」から連れ込む相手を 1 人選びます。",
    ),
    (
        "ミュージシャン",
        "「夜のアクション」を押すとパーティを開きます（ゲーム中 1 回だけ）。",
    ),
    (
        "ワンころ",
        "最初の夜に「夜のアクション」から飼い主を 1 人選びます。",
    ),
    (
        "あごむに破道砲",
        "第 3 夜から「夜のアクション」で道連れにする相手を選べます。それまでは待機です。",
    ),
    (
        "ネット民",
        "夜のあいだも発言できます。昼は発言できないので、夜に情報を出しましょう。",
    ),
];

const PASSIVE_TODO: &str =
    "夜にやることはありません。「夜のアクション」を押しても何も起きないので、朝まで待ちましょう。";

const PHASES: &[(&str, (&str, &str))] = &[("night", ("🌙 夜のフェーズ", "・時間は 1 分です。ネット民以外は発言できません。\n・能力がある人は「夜のアクション」ボタンから対象を選びます。結果はあなたにだけ届きます。\n・人狼は 1 人を襲います。朝になると、夜に起きたことが発表されます。")), ("day", ("☀️ 昼の議論", "・全員で話し合って、人狼だと思う人を探します（ネット民は発言できません）。\n・占い師などは、結果を言うかどうか作戦を考えましょう。\n・議長は「スキップ」で議論を終えたり、1 回だけ「強制投票」ができます。\n・時間が来ると投票に移ります。")), ("vote", ("🗳️ 投票フェーズ", "・生きている人は、追放したい人を 1 人選びます。時間は 40 秒です。\n・いちばん票が多かった人が追放されます。投票がなければ追放はありません。\n・ハゲは追放されると勝ち。よく考えて投票しましょう。"))];

fn __data__roles() -> &'static HashMap<String, (String, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, String)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data_ROLE_IDS() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

// UNIMPLEMENTED: function register_roles: parameter `help_roles` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:73:0)

fn role_id(role: String, use_slug: Option<bool>) -> String {
    "URL に使う役職 ID。use_slug を省くと ROLE_URL_USE_SLUG に従う。";
    if if use_slug == () {
        ROLE_URL_USE_SLUG
    } else {
        use_slug
    } {
        if __data_ROLE_IDS().get(&role).cloned() {
            return __data_ROLE_IDS()[(role) as usize];
        }
    }
    quote(role)
}

fn role_url(role: Option<String>) -> String {
    if role {
        format!("{}/{}", ROLE_GUIDE_BASE_URL, role_id(role))
    } else {
        ROLE_GUIDE_BASE_URL.to_string()
    }
}

fn team_of(role: String) -> String {
    __data__roles().get(&role).cloned().unwrap_or(("不明", ""))[0]
}

fn win_condition(role: String) -> String {
    if WIN_OVERRIDES.iter().any(|(k, _)| *k == role) {
        return WIN_OVERRIDES
            .iter()
            .find(|(k, _)| *k == role)
            .map(|(_, v)| *v)
            .unwrap()
            .to_string();
    }
    if WOLF_SIDE.contains(&role) {
        return "人狼の数が村人と同じ以上になれば、人狼陣営の勝ちです。".to_string();
    }
    if team_of(role) == "第三者陣営" {
        return "人狼が全滅すれば勝ち（勝敗の判定では村人側として数えられます）。".to_string();
    }
    "人狼を全員追放・退治すれば、村人陣営の勝ちです。".to_string()
}

fn night_todo(role: String) -> String {
    NIGHT_TODO
        .iter()
        .find(|(k, _)| *k == role)
        .map(|(_, v)| *v)
        .unwrap_or(PASSIVE_TODO)
        .to_string()
}

fn guide_fields(role: String) -> Vec<(String, String)> {
    "役職ガイドの (見出し, 本文) の一覧。未知の役職でも汎用の文章を返す。";
    (team, desc) = __data__roles().get(&role).cloned().unwrap_or((
        "不明",
        "この役職の説明はまだありません。下のリンクを見てください。",
    ));
    vec![
        ("陣営".to_string(), team),
        ("能力".to_string(), desc),
        ("勝利条件".to_string(), win_condition(role)),
        ("今夜やること".to_string(), night_todo(role)),
        ("くわしく".to_string(), role_url(Some(role))),
    ]
}

fn guide_text(role: String) -> String {
    "役職ガイドを V2 パネル用のテキスト（1 行 1 項目）で返す。";
    guide_fields(role)
        .iter()
        .map(|(name, value)| format!("🔰 {}: {}", name, value[unimplemented!()]))
        .collect()
        .join("\n")
}

fn phase_text(phase: String, role: Option<String>) -> (String, String) {
    "フェーズヘルプの (タイトル, 本文) をテキストで返す（phase_embed の V2 版）。";
    (title, body) = PHASES
        .iter()
        .find(|(k, _)| *k == phase)
        .map(|(_, v)| *v)
        .unwrap_or(("❓ このフェーズ", "画面の案内に従ってください。"));
    let mut lines = vec![body];
    if role {
        let mut heading = if phase == "night" {
            format!("あなた（{}）の今夜やること", role)
        } else {
            format!("あなたの役職: {}", role)
        };
        lines.push(format!("**{}**", heading));
        lines.push(if phase == "night" {
            night_todo(role)
        } else {
            win_condition(role)
        });
    }
    lines.push(format!("役職ガイド: {}", role_url(role)));
    (title, lines.join("\n"))
}

// UNIMPLEMENTED: class PhaseHelpButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/jinrou_guide.py:140:0)

fn main() {
    let mut WOLF_SIDE = frozenset(unimplemented!());
}
