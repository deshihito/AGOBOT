//! 人狼の役職定義・定数・白黒判定。
//!
//! 元: core/game/jinrou/common.py（定数・HELP_ROLES・白黒判定・裏役職表）
//!     core/game/jinrou/jinrou_guide.py の WOLF_SIDE（陣営定義の単一ソース）
//!     core/game/jinrou/views.py の BASE_ROLES / パッシブ役職リスト

/// 参加人数上限（投票セレクト 25 件 - スキップ 1 件 = 24）。
pub const MAX_PLAYERS: usize = 24;
/// ゲーム開始に必要な最小人数（gameloop.py: 5人未満は中止）。
pub const MIN_PLAYERS: usize = 5;

/// レート（Elo）システム定数。
pub const ELO_STARTING_RATING: i64 = 1500;
pub const ELO_BASE_K: f64 = 32.0;
/// 人狼陣営勝利時は獲得レートを多めにする。
pub const ELO_WOLF_WIN_K: f64 = 48.0;

// 役職名（Python 版の文字列そのまま）。
pub const VILLAGER: &str = "一般通過あごむに";
pub const TOUGH_MUNI: &str = "タフむに";
pub const SEER: &str = "占い師";
pub const MEDIUM: &str = "霊媒師";
pub const GREAT_MEDIUM: &str = "大霊媒師";
pub const KNIGHT: &str = "騎士";
pub const TRAPPER: &str = "罠師";
pub const NYUROU: &str = "入狼";
pub const BAKER: &str = "パン屋";
pub const MAASAI: &str = "マサイ族";
pub const CHAIRMAN: &str = "議長";
pub const MARBLE_BREAKER: &str = "ビー玉ブレイカー";
pub const LOVERS: &str = "リア充";
pub const NOBLE: &str = "貴族";
pub const SLAVE: &str = "奴隷";
pub const PARTY_PERSON: &str = "陽キャ";
pub const MUSICIAN: &str = "ミュージシャン";
pub const WEREWOLF: &str = "人狼";
pub const BIG_WOLF: &str = "デカ狼";
pub const MADMAN: &str = "狂人";
pub const FANATIC: &str = "狂信者";
pub const HAGE: &str = "ハゲ";
pub const BAT_MUNI: &str = "コウモリむに";
pub const MENHERA: &str = "メンヘラ";
pub const CANNON: &str = "あごむに破道砲";
pub const WANKORO: &str = "ワンころ";
pub const MOKUMOKU: &str = "もくもく";
pub const YANDERE: &str = "ヤンデレ";
pub const NETIZEN: &str = "ネット民";
pub const AHO: &str = "アホ";

/// ヘルプ用役職リスト（役職名, 陣営, 説明, 画像ファイル名, id）。
/// Python 版 common.HELP_ROLES の全 30 件をそのまま写したもの。
pub const HELP_ROLES: [(&str, &str, &str, &str, &str); 30] = [
    ("一般通過あごむに", "村人陣営", "空気。", "NOMAL.PNG", "villager"),
    ("タフむに", "村人陣営", "殺された時に最後の一撃で相手を道連れにする根性の一般通過。", "TAHUMUNI.PNG", "tough-muni"),
    ("占い師", "村人陣営", "毎晩1人を占える。安物のビー玉を使って白か黒かを見抜く。", "URANAI.PNG", "seer"),
    ("霊媒師", "村人陣営", "昨日追放された者が白か黒か分かる。占い師とは商売敵なので中が悪い。", "REIBAI.PNG", "medium"),
    ("大霊媒師", "村人陣営", "霊媒師の上位職。追放者の白黒を自動通知に加え、夜に死者ならば誰でも調べられ役職まで判明する。", "DAIREIBAI.PNG", "great-medium"),
    ("騎士", "村人陣営", "毎晩1人をつまようじで守る。自分は守れない不器用なやつ。", "KISHI.PNG", "knight"),
    ("罠師", "村人陣営", "騎士の上位職。対象を守るだけでなく、狼が守った対象を襲撃した場合にその狼を返り討ちにする。", "WANASI.PNG", "trapper"),
    ("入狼", "村人陣営", "人狼のような名前の村人。占われると黒判定が出る不幸なやつ。", "NYUROU.PNG", "nyurou"),
    ("パン屋", "村人陣営", "生きていれば朝にパンを配る。飯を食え。", "PANYA.PNG", "baker"),
    ("マサイ族", "村人陣営", "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。", "MASAI.PNG", "maasai"),
    ("議長", "村人陣営", "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。", "GITYO.PNG", "chairman"),
    ("ビー玉ブレイカー", "村人陣営", "占い師の判定が30%の確率でひっくり返る。", "BI-BURE.PNG", "marble-breaker"),
    ("リア充", "村人陣営", "2人1組で存在し、お互いが誰かを知っている。片方が死ぬともう片方も道連れになる。実は片方が不倫しているが見た目が同じにしか見えないのでどちらかかは分からない", "RIAJUU.PNG", "lovers"),
    ("貴族", "村人陣営", "奴隷とセットで発生。死亡判定を自動的に奴隷に肩代わりさせることができる（奴隷が存在する場合）。奴隷が誰か分かる。", "KIZOKU.PNG", "noble"),
    ("奴隷", "村人陣営", "貴族とセットで発生。貴族が死ぬと代わりに死ぬ。貴族が誰か分かる。", "DOREI.PNG", "slave"),
    ("陽キャ", "村人陣営", "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら陽キャが死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は酔い潰してそのプレイヤーの夜のアクションをキャンセルする。", "765f556c89af682d.png", "party-person"),
    ("ミュージシャン", "村人陣営", "陽キャの発展職。ゲーム中1度だけ夜にパーティを開催してランダムに4人を招待できる。招待者は殺されなくなり夜のアクションもキャンセル。ただし人狼/デカ狼が混じっていた場合30%で招待者の中の非狼陣営が1人死亡。", "246d72bdb68e5372.png", "musician"),
    ("人狼", "人狼陣営", "村人を食べる。仲間同士は誰が人狼か知っている。", "JINROU.PNG", "werewolf"),
    ("デカ狼", "人狼陣営", "占い師を賄賂で黙らせる人狼。占い師に白判定を出させる。霊媒師には黒と出る。", "DEKAROU.PNG", "big-wolf"),
    ("狂人", "人狼陣営", "人狼の味方をする人間。人狼が誰かは知らないが、とにかく場を乱す。", "KYOJIN.PNG", "madman"),
    ("狂信者", "人狼陣営", "人狼とデカ狼が誰かを知っている熱狂的なファン。人狼陣営の参謀。", "KYOUSINSYA.PNG", "fanatic"),
    ("ハゲ", "第三者陣営", "追放されたら勝利。髪の毛が観測できないバグのせいで目立ちすぎる。", "HAGE.PNG", "hage"),
    ("コウモリむに", "第三者陣営", "ハゲの上位職。ただし最後まで生き残れば追加勝利できる。", "KOUMORI.PNG", "bat-muni"),
    ("メンヘラ", "第三者陣営", "自分に関与した（占う、守る、食べる）者を物理的に消去する。占うと黒判定が出る。", "MENHERA.PNG", "menhera"),
    ("あごむに破道砲", "第三者陣営", "自爆して対象を道連れにする。さらにもう1人も誤発で巻き込む。（※3日目の夜以降に使用可能）", "AGOMUNIHADOHOU.PNG", "agomuni-cannon"),
    ("ワンころ", "第三者陣営", "最初に飼い主を決める。飼い主が死ぬかいない場合は野良化して人狼になる。占うと黒判定が出る。", "WANKORO.PNG", "wankoro"),
    ("もくもく", "第三者陣営", "ビー玉ブレイカーの発展職。3フェーズ全員の役職構成が非公開になる。死ぬと即時に役職構成が公開される。夜の行動ログももくもくになる", "cd60d2fa8afdb21f.png", "mokumoku"),
    ("ヤンデレ", "人狼陣営", "メンヘラの発展職、人狼1人をランダムに選びその人狼に夜干渉した人間を殺す。", "YANDERE.PNG", "yandere"),
    ("ネット民", "村人陣営", "一般の役職と違い夜に発言でき昼に発言できない。", "af863387bd48b0f5.png", "netizen"),
    ("アホ", "村人陣営", "役職効果はなく村人陣営。占うと白判定となる。表示上はメンヘラ、ハゲ、狂人のいずれかに偽装されている。", "NOMAL.PNG", "aho"),
];

/// 役職名から HELP_ROLES の行を引く。
pub fn help_role(
    role: &str,
) -> Option<&'static (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
)> {
    HELP_ROLES.iter().find(|r| r.0 == role)
}

/// 役職の陣営（HELP_ROLES の第2要素）。未知の役職は None。
pub fn role_side(role: &str) -> Option<&'static str> {
    help_role(role).map(|r| r.1)
}

/// 勝敗・人数比べで人狼側として数える役職（jinrou_guide.WOLF_SIDE）。
/// ワンころは飼い主の状態で変わるためここには含めない（state::JinrouGame::is_wolf_side 参照）。
pub fn is_wolf_side_role(role: &str) -> bool {
    matches!(role, WEREWOLF | BIG_WOLF | MADMAN | FANATIC | YANDERE)
}

/// 占い師に黒判定が出る役職（common.BLACK_ROLES_URANAI）。
pub fn uranai_is_black(role: &str) -> bool {
    matches!(role, WEREWOLF | NYUROU | WANKORO | MENHERA | YANDERE)
}

/// 霊媒師に黒判定が出る役職（common.BLACK_ROLES_REIBAI。デカ狼も黒）。
pub fn reibai_is_black(role: &str) -> bool {
    matches!(
        role,
        WEREWOLF | BIG_WOLF | NYUROU | WANKORO | MENHERA | YANDERE
    )
}

/// 占い結果の白黒（common.uranai_color）。デカ狼の「白」化は呼び出し側
/// （night::divine_result）が先に処理する。ここは役職そのものへの判定。
pub fn uranai_color(role: &str) -> &'static str {
    if uranai_is_black(role) {
        "黒"
    } else {
        "白"
    }
}

/// 霊媒結果の白黒（common.reibai_color）。
pub fn reibai_color(role: &str) -> &'static str {
    if reibai_is_black(role) {
        "黒"
    } else {
        "白"
    }
}

/// 裏役職の判明トリガー（common.URA_YAKUSHOKU の第1要素）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UraTrigger {
    /// 勝敗決着時のみ判明（"end"）。
    End,
    /// 死亡時または勝敗決着時に判明（"death_or_end"）。
    DeathOrEnd,
}

/// 裏役職表（common.URA_YAKUSHOKU）: 役職 → (判明トリガー, 偽装役職)。
/// アホの偽装役職は None（メンヘラ/ハゲ/狂人からランダム。AHO_FAKE_CANDIDATES）。
pub fn ura_yakushoku(role: &str) -> Option<(UraTrigger, Option<&'static str>)> {
    match role {
        NYUROU => Some((UraTrigger::End, Some(VILLAGER))),
        MOKUMOKU => Some((UraTrigger::DeathOrEnd, Some(VILLAGER))),
        MARBLE_BREAKER => Some((UraTrigger::End, Some(VILLAGER))),
        TOUGH_MUNI => Some((UraTrigger::DeathOrEnd, Some(VILLAGER))),
        AHO => Some((UraTrigger::End, None)),
        _ => None,
    }
}

/// アホの偽装役職候補（common.AHO_FAKE_CANDIDATES）。
pub const AHO_FAKE_CANDIDATES: [&str; 3] = [MENHERA, HAGE, MADMAN];

/// 役職の発展（昇格）先（lifecycle.assign_roles の promotion_map）。
pub fn promotion_of(role: &str) -> Option<&'static str> {
    match role {
        WEREWOLF => Some(BIG_WOLF),
        KNIGHT => Some(TRAPPER),
        VILLAGER => Some(TOUGH_MUNI),
        MADMAN => Some(FANATIC),
        NYUROU => Some(WANKORO),
        HAGE => Some(BAT_MUNI),
        MEDIUM => Some(GREAT_MEDIUM),
        PARTY_PERSON => Some(MUSICIAN),
        MARBLE_BREAKER => Some(MOKUMOKU),
        MENHERA => Some(YANDERE),
        _ => None,
    }
}

/// 昇格確率（35%）と候補プール採用確率（65%）。
pub const PROMOTION_CHANCE: f64 = 0.35;
pub const CANDIDATE_PICK_CHANCE: f64 = 0.65;
/// 2人役職（リア充/貴族奴隷）の発生確率と発生条件の最小人数。
pub const PAIR_CHANCE: f64 = 0.3;
pub const PAIR_MIN_PLAYERS: usize = 8;

/// 役職配布の候補プール（lifecycle.assign_roles の candidates 固定リスト）。
pub const CANDIDATE_ROLES: [&str; 15] = [
    SEER,
    KNIGHT,
    MEDIUM,
    BAKER,
    MAASAI,
    NYUROU,
    CHAIRMAN,
    MARBLE_BREAKER,
    PARTY_PERSON,
    MADMAN,
    HAGE,
    MENHERA,
    CANNON,
    NETIZEN,
    AHO,
];

/// 夜にアクションを持たない役職（views.py の passive_roles）。
pub const PASSIVE_NIGHT_ROLES: [&str; 17] = [
    VILLAGER,
    MEDIUM,
    MADMAN,
    HAGE,
    BAT_MUNI,
    MENHERA,
    BAKER,
    NYUROU,
    TOUGH_MUNI,
    FANATIC,
    MARBLE_BREAKER,
    MOKUMOKU,
    LOVERS,
    NOBLE,
    SLAVE,
    CHAIRMAN,
    AHO,
];

/// もくもく効果が有効なターン数の上限（3フェーズ）。
pub const MOKUMOKU_MAX_TURNS: u32 = 3;
/// もくもく効果中かどうか（生存中のもくもくがいて、上限ターン未満）。
pub fn mokumoku_active(has_alive_mokumoku: bool, mokumoku_turns: u32) -> bool {
    has_alive_mokumoku && mokumoku_turns < MOKUMOKU_MAX_TURNS
}

#[cfg(test)]
mod tests {
    use super::*;

    // オラクル: Python 原本（common.py）を実行して採取した値と照合。
    #[test]
    fn constants_match_python() {
        assert_eq!(MAX_PLAYERS, 24);
        assert_eq!(ELO_STARTING_RATING, 1500);
        assert_eq!(ELO_BASE_K, 32.0);
        assert_eq!(ELO_WOLF_WIN_K, 48.0);
        assert_eq!(HELP_ROLES.len(), 30);
        assert_eq!(AHO_FAKE_CANDIDATES, ["メンヘラ", "ハゲ", "狂人"]);
    }

    #[test]
    fn help_roles_sides_and_slugs() {
        // (役職, 陣営, slug) は Python の HELP_ROLES と一致すること。
        let expect: [(&str, &str, &str); 30] = [
            ("一般通過あごむに", "村人陣営", "villager"),
            ("タフむに", "村人陣営", "tough-muni"),
            ("占い師", "村人陣営", "seer"),
            ("霊媒師", "村人陣営", "medium"),
            ("大霊媒師", "村人陣営", "great-medium"),
            ("騎士", "村人陣営", "knight"),
            ("罠師", "村人陣営", "trapper"),
            ("入狼", "村人陣営", "nyurou"),
            ("パン屋", "村人陣営", "baker"),
            ("マサイ族", "村人陣営", "maasai"),
            ("議長", "村人陣営", "chairman"),
            ("ビー玉ブレイカー", "村人陣営", "marble-breaker"),
            ("リア充", "村人陣営", "lovers"),
            ("貴族", "村人陣営", "noble"),
            ("奴隷", "村人陣営", "slave"),
            ("陽キャ", "村人陣営", "party-person"),
            ("ミュージシャン", "村人陣営", "musician"),
            ("人狼", "人狼陣営", "werewolf"),
            ("デカ狼", "人狼陣営", "big-wolf"),
            ("狂人", "人狼陣営", "madman"),
            ("狂信者", "人狼陣営", "fanatic"),
            ("ハゲ", "第三者陣営", "hage"),
            ("コウモリむに", "第三者陣営", "bat-muni"),
            ("メンヘラ", "第三者陣営", "menhera"),
            ("あごむに破道砲", "第三者陣営", "agomuni-cannon"),
            ("ワンころ", "第三者陣営", "wankoro"),
            ("もくもく", "第三者陣営", "mokumoku"),
            ("ヤンデレ", "人狼陣営", "yandere"),
            ("ネット民", "村人陣営", "netizen"),
            ("アホ", "村人陣営", "aho"),
        ];
        for (name, side, slug) in expect {
            let row = help_role(name).unwrap_or_else(|| panic!("missing role {name}"));
            assert_eq!(row.1, side, "{name} side");
            assert_eq!(row.4, slug, "{name} slug");
            assert_eq!(role_side(name), Some(side));
        }
        assert_eq!(role_side("存在しない役職"), None);
    }

    #[test]
    fn uranai_reibai_colors_match_python_oracle() {
        // Python: uranai 黒 = {人狼, 入狼, ワンころ, メンヘラ, ヤンデレ}
        //         reibai 黒 = 上記 + デカ狼。それ以外は全役職とも白。
        for row in HELP_ROLES {
            let role = row.0;
            let u = if matches!(role, "人狼" | "入狼" | "ワンころ" | "メンヘラ" | "ヤンデレ")
            {
                "黒"
            } else {
                "白"
            };
            let r = if matches!(
                role,
                "人狼" | "デカ狼" | "入狼" | "ワンころ" | "メンヘラ" | "ヤンデレ"
            ) {
                "黒"
            } else {
                "白"
            };
            assert_eq!(uranai_color(role), u, "uranai {role}");
            assert_eq!(reibai_color(role), r, "reibai {role}");
        }
        // デカ狼は占い白・霊媒黒（オラクルでも確認済み）。
        assert_eq!(uranai_color(BIG_WOLF), "白");
        assert_eq!(reibai_color(BIG_WOLF), "黒");
    }

    #[test]
    fn ura_table_match_python() {
        assert_eq!(
            ura_yakushoku(NYUROU),
            Some((UraTrigger::End, Some(VILLAGER)))
        );
        assert_eq!(
            ura_yakushoku(MOKUMOKU),
            Some((UraTrigger::DeathOrEnd, Some(VILLAGER)))
        );
        assert_eq!(
            ura_yakushoku(MARBLE_BREAKER),
            Some((UraTrigger::End, Some(VILLAGER)))
        );
        assert_eq!(
            ura_yakushoku(TOUGH_MUNI),
            Some((UraTrigger::DeathOrEnd, Some(VILLAGER)))
        );
        assert_eq!(ura_yakushoku(AHO), Some((UraTrigger::End, None)));
        assert_eq!(ura_yakushoku(SEER), None);
    }

    #[test]
    fn promotion_map_match_python() {
        let pairs = [
            (WEREWOLF, BIG_WOLF),
            (KNIGHT, TRAPPER),
            (VILLAGER, TOUGH_MUNI),
            (MADMAN, FANATIC),
            (NYUROU, WANKORO),
            (HAGE, BAT_MUNI),
            (MEDIUM, GREAT_MEDIUM),
            (PARTY_PERSON, MUSICIAN),
            (MARBLE_BREAKER, MOKUMOKU),
            (MENHERA, YANDERE),
        ];
        for (from, to) in pairs {
            assert_eq!(promotion_of(from), Some(to), "{from}");
        }
        assert_eq!(promotion_of(SEER), None);
        assert_eq!(promotion_of(BIG_WOLF), None);
    }
}
