//! WEB ゲームジャンル（/games）のカタログ。純粋データ＋参照だけのモジュール。
//!
//! 原本: deshihito/BOT web/lib/games-catalog.ts
//! ゲームを1本足すときは、games_catalog_data.rs に1エントリ追加する
//! （データ表は原本から機械抽出した生成ファイル）。
//! 一覧ハブ（/games）と sitemap はこのカタログから自動で生成される。

mod games_catalog_data;

use super::civil_from_days;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebGameStatus {
    Playable,
    ComingSoon,
}

impl WebGameStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            WebGameStatus::Playable => "playable",
            WebGameStatus::ComingSoon => "coming-soon",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameGuide {
    pub href: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WebGame {
    /// URL スラッグ（/games/<slug>）。
    pub slug: &'static str,
    /// 表示名。
    pub title: &'static str,
    /// 一覧と詳細に出す短い説明。
    pub description: &'static str,
    /// 遊べる状態か、準備中か。
    pub status: WebGameStatus,
    /// Discord アクティビティ（埋め込み）内でもプレイできるか。
    pub activity: bool,
    /// プレイ人数の目安表示。
    pub players: &'static str,
    /// 格下げタイトルか（削減監査 2026-11-15 で決定）。
    /// 一覧ハブでは通常タイトルの後ろに分離表示され、日替わりおすすめの候補からも外れる。
    /// 検索・絞り込み・直接 URL では通常どおり辿れる。
    pub demoted: bool,
    /// ジャンルセクションへの所属（GAME_GENRES の id）。
    /// 指定したタイトルは通常の一覧から外れ、ハブ先頭のジャンルセクションに分離表示される。
    pub genre: Option<&'static str>,
    /// 詳細ヘッダーに出す関連ガイドへの導線（任意）。
    pub guide: Option<GameGuide>,
    /// 外部サイトへのリンク（指定時は /games/<slug> のページを持たず、
    /// 一覧ハブのカードはこの URL へ外部リンクになる。
    /// サイトマップ・詳細ページ・ランダム選出の対象外）。
    pub external_href: Option<&'static str>,
}

impl WebGame {
    /// データ表で省略された任意項目の既定値（原本の optional フィールド不在に相当）。
    pub const DEFAULT: WebGame = WebGame {
        slug: "",
        title: "",
        description: "",
        status: WebGameStatus::Playable,
        activity: false,
        players: "",
        demoted: false,
        genre: None,
        guide: None,
        external_href: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameGenre {
    /// ジャンル id（WebGame.genre と対応）。
    pub id: &'static str,
    /// セクション見出しと絞り込みチップの表示名。
    pub label: &'static str,
    /// セクションに出す短い説明（1行）。
    pub description: &'static str,
}

/// ハブ先頭に専用セクションを出すジャンル。並び順がそのまま表示順で、
/// 先頭の WORLD BOX がハブの一番上に来る。
pub const GAME_GENRES: &[GameGenre] = &[GameGenre {
    id: "worldbox",
    label: "WORLD BOX",
    description: "共有ワールドを歩き、国を作り、経済で遊ぶ場所",
}];

/// 原本: WEB_GAMES（データ表は games_catalog_data.rs）。
pub fn web_games() -> &'static [WebGame] {
    games_catalog_data::WEB_GAMES
}

/// 原本: getWebGame。
pub fn get_web_game(slug: &str) -> Option<&'static WebGame> {
    web_games().iter().find(|game| game.slug == slug)
}

/// 原本: playableGames。
pub fn playable_games() -> impl Iterator<Item = &'static WebGame> {
    web_games()
        .iter()
        .filter(|game| game.status == WebGameStatus::Playable)
}

/// 原本: getGameGenre。
pub fn get_game_genre(id: &str) -> Option<&'static GameGenre> {
    GAME_GENRES.iter().find(|genre| genre.id == id)
}

/// そのジャンルに所属するタイトル（カタログ順）。原本: gamesInGenre。
pub fn games_in_genre<'a>(id: &'a str) -> impl Iterator<Item = &'static WebGame> + 'a {
    web_games()
        .iter()
        .filter(move |game| game.genre == Some(id))
}

/// 日付キー（Asia/Tokyo の YYYY-MM-DD）。ハブの「今日のデイリー」選出の基準。
/// 原本: jstDateKey。引数は Unix ミリ秒。
pub fn jst_date_key(epoch_ms: i64) -> String {
    let jst = epoch_ms + 9 * 60 * 60 * 1000;
    let (y, m, d) = civil_from_days(jst.div_euclid(86_400_000));
    format!("{y:04}-{m:02}-{d:02}")
}

/// 文字列から決定的なハッシュを作る（ワードルの日付シードと同じ FNV-1a）。
/// 原本は charCodeAt（UTF-16 コードユニット）単位で回すため、こちらも合わせる。
fn daily_hash(key: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for unit in key.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// その日のおすすめ（日替わり選出）。JST の日付だけから決定的に選ぶため、
/// 同じ日は誰が見ても同じ顔ぶれになり、翌日には変わる。
/// デイリー帯で別枠表示するワードル、格下げタイトル、ジャンルセクションに
/// 常設されるタイトルは候補から除く。
/// 原本: dailyPicksFor（date は Unix ミリ秒、count 既定 3）。
pub fn daily_picks_for(epoch_ms: i64, count: usize) -> Vec<&'static WebGame> {
    let pool: Vec<&WebGame> = playable_games()
        .filter(|game| game.slug != "wordle" && !game.demoted && game.genre.is_none())
        .collect();
    let mut seed = daily_hash(&jst_date_key(epoch_ms)) as i32;
    // mulberry32: シード付き疑似乱数。選出の再現性だけが目的なので軽いもので足りる。
    let mut rand = move || -> f64 {
        seed = seed.wrapping_add(0x6d2b79f5);
        let mut t = (seed ^ ((seed as u32) >> 15) as i32).wrapping_mul(1 | seed);
        t = (t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(61 | t))) ^ t;
        (((t ^ ((t as u32) >> 14) as i32) as u32) as f64) / 4_294_967_296.0
    };
    let mut shuffled = pool;
    let len = shuffled.len();
    for i in (1..len).rev() {
        let j = (rand() * (i + 1) as f64).floor() as usize;
        shuffled.swap(i, j);
    }
    shuffled.into_iter().take(count).collect()
}

/// 原本: dailyPicksFor(date)（count 既定値 3）。
pub fn daily_picks(epoch_ms: i64) -> Vec<&'static WebGame> {
    daily_picks_for(epoch_ms, 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_basics() {
        assert_eq!(web_games().len(), 98);
        assert_eq!(get_web_game("chess").unwrap().title, "チェス");
        assert_eq!(get_web_game("no-such-game"), None);
        assert!(playable_games().count() > 0);
        assert!(playable_games().all(|g| g.status == WebGameStatus::Playable));
        assert_eq!(get_game_genre("worldbox").unwrap().label, "WORLD BOX");
        assert_eq!(get_game_genre("nope"), None);
        let in_genre: Vec<_> = games_in_genre("worldbox").collect();
        assert!(!in_genre.is_empty());
        assert!(in_genre.iter().all(|g| g.genre == Some("worldbox")));
    }

    #[test]
    fn jst_date_key_boundaries() {
        // 2026-12-01T00:00:00Z は JST では同日 09:00。
        assert_eq!(jst_date_key(1_796_083_200_000), "2026-12-01");
        // 2026-11-30T14:59:59Z は JST では 11-30 23:59:59。
        assert_eq!(jst_date_key(1_796_050_799_000), "2026-11-30");
        // 2026-11-30T15:00:00Z は JST では 12-01 00:00。
        assert_eq!(jst_date_key(1_796_050_800_000), "2026-12-01");
        assert_eq!(jst_date_key(0), "1970-01-01");
    }

    #[test]
    fn daily_picks_match_original_js() {
        // 原本 games-catalog.ts を Node で実行して採取した期待値。
        let slugs = |ms: i64| daily_picks(ms).iter().map(|g| g.slug).collect::<Vec<_>>();
        assert_eq!(slugs(1_796_083_200_000), vec!["chess", "dreaming", "slot"]);
        assert_eq!(slugs(1_767_225_600_000), vec!["quiz", "mole", "countdown"]);
        assert_eq!(slugs(0), vec!["balancestack", "babanuki", "battleship"]);
    }

    #[test]
    fn daily_picks_are_deterministic_and_filtered() {
        // 2026-12-01 の日中（JST）。
        let noon = 1_796_083_200_000 + 3 * 3_600_000;
        let a = daily_picks(noon);
        let b = daily_picks(noon + 60_000);
        assert_eq!(a.len(), 3);
        assert_eq!(
            a.iter().map(|g| g.slug).collect::<Vec<_>>(),
            b.iter().map(|g| g.slug).collect::<Vec<_>>()
        );
        for g in &a {
            assert_ne!(g.slug, "wordle");
            assert!(!g.demoted);
            assert!(g.genre.is_none());
            assert_eq!(g.status, WebGameStatus::Playable);
        }
        // 翌日は（ほぼ確実に）顔ぶれが変わる前提で、決定的であることだけを見る:
        // 同じ計算を繰り返しても同じ結果になる。
        let next = daily_picks(noon + 86_400_000);
        assert_eq!(next.len(), 3);
        assert_eq!(daily_picks_for(noon, 0).len(), 0);
        assert_eq!(daily_picks_for(noon, 5).len(), 5);
    }
}
