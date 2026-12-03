//! HoYoWiki（HoYoLAB 公式 Wiki）のキャラ図鑑へのランダムリンク用データと選出。
//!
//! 原本: deshihito/BOT web/lib/hoyo-random.ts
//! 出典: HoYoWiki 公式 API（sg-wiki-api.hoyolab.com）の get_menus /
//! get_entry_page_list で 2026-12-01 に取得した各作品のキャラ図鑑メニューの
//! 全エントリ（原神 menu 2 / スタレ menu 104 / ゼンゼロ menu 8）。
//! 新キャラが増えたら同じ API で再取得して hoyo_data.rs を差し替える。
//! URL は pc 版エントリページ + 日本語指定。

mod hoyo_data;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HoyoGame {
    Genshin,
    Hsr,
    Zzz,
}

pub const HOYO_GAMES: [HoyoGame; 3] = [HoyoGame::Genshin, HoyoGame::Hsr, HoyoGame::Zzz];

impl HoyoGame {
    /// URL・キーに使う識別子（"genshin" / "hsr" / "zzz"）。
    pub fn as_str(&self) -> &'static str {
        match self {
            HoyoGame::Genshin => "genshin",
            HoyoGame::Hsr => "hsr",
            HoyoGame::Zzz => "zzz",
        }
    }

    /// 原本: HOYO_GAME_LABELS。
    pub fn label(&self) -> &'static str {
        match self {
            HoyoGame::Genshin => "原神",
            HoyoGame::Hsr => "崩壊：スターレイル",
            HoyoGame::Zzz => "ゼンレスゾーンゼロ",
        }
    }

    /// 原本: HOYO_CHARACTERS[game]。
    pub fn characters(&self) -> &'static [HoyoCharacter] {
        match self {
            HoyoGame::Genshin => hoyo_data::GENSHIN,
            HoyoGame::Hsr => hoyo_data::HSR,
            HoyoGame::Zzz => hoyo_data::ZZZ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoyoCharacter {
    pub id: &'static str,
    pub name: &'static str,
}

/// 原本: isHoyoGame（文字列が作品キーならその値、違えば None）。
pub fn is_hoyo_game(value: &str) -> Option<HoyoGame> {
    HOYO_GAMES.iter().find(|g| g.as_str() == value).copied()
}

/// 原本: hoyoWikiUrl。
pub fn hoyo_wiki_url(game: HoyoGame, id: &str) -> String {
    format!(
        "https://wiki.hoyolab.com/pc/{}/entry/{}?lang=ja-jp",
        game.as_str(),
        id
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoyoPick {
    pub id: &'static str,
    pub name: &'static str,
    pub game: HoyoGame,
    pub url: String,
}

/// プールから 1 件を一様ランダムに選ぶ。game 省略時は 3 作品の全キャラを
/// 合わせたプール（キャラ単位で一様）。rng は [0, 1) の一様乱数を返す関数で、
/// テスト用に差し替え可能（原本の rng 引数に相当）。
/// 原本: pickRandomCharacter。
pub fn pick_random_character(game: Option<HoyoGame>, rng: &mut dyn FnMut() -> f64) -> HoyoPick {
    let pool_len = match game {
        Some(g) => g.characters().len(),
        None => HOYO_GAMES.iter().map(|g| g.characters().len()).sum(),
    };
    let idx = ((rng() * pool_len as f64).floor() as usize).min(pool_len - 1);
    match game {
        Some(g) => {
            let c = &g.characters()[idx];
            HoyoPick {
                id: c.id,
                name: c.name,
                game: g,
                url: hoyo_wiki_url(g, c.id),
            }
        }
        None => {
            let mut rest = idx;
            for g in HOYO_GAMES {
                let chars = g.characters();
                if rest < chars.len() {
                    let c = &chars[rest];
                    return HoyoPick {
                        id: c.id,
                        name: c.name,
                        game: g,
                        url: hoyo_wiki_url(g, c.id),
                    };
                }
                rest -= chars.len();
            }
            unreachable!("idx はプール長未満に丸めている");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_keys_and_labels() {
        assert_eq!(is_hoyo_game("genshin"), Some(HoyoGame::Genshin));
        assert_eq!(is_hoyo_game("hsr"), Some(HoyoGame::Hsr));
        assert_eq!(is_hoyo_game("zzz"), Some(HoyoGame::Zzz));
        assert_eq!(is_hoyo_game("gi"), None);
        assert_eq!(HoyoGame::Hsr.label(), "崩壊：スターレイル");
    }

    #[test]
    fn character_table_sizes() {
        // 原本データの件数（2026-12-01 取得分）。
        assert_eq!(HoyoGame::Genshin.characters().len(), 134);
        assert_eq!(HoyoGame::Hsr.characters().len(), 96);
        assert_eq!(HoyoGame::Zzz.characters().len(), 65);
        assert_eq!(HoyoGame::Genshin.characters()[0].name, "ダニカ");
        assert_eq!(HoyoGame::Zzz.characters()[64].id, "2");
    }

    #[test]
    fn wiki_url() {
        assert_eq!(
            hoyo_wiki_url(HoyoGame::Genshin, "13836"),
            "https://wiki.hoyolab.com/pc/genshin/entry/13836?lang=ja-jp"
        );
    }

    #[test]
    fn pick_with_fixed_rng() {
        let first = pick_random_character(Some(HoyoGame::Hsr), &mut || 0.0);
        assert_eq!(first.id, HoyoGame::Hsr.characters()[0].id);
        let last = pick_random_character(Some(HoyoGame::Hsr), &mut || 0.999999);
        assert_eq!(
            last.id,
            HoyoGame::Hsr.characters()[HoyoGame::Hsr.characters().len() - 1].id
        );
        // 全プール: 先頭は原神、末尾はゼンゼロ。
        let head = pick_random_character(None, &mut || 0.0);
        assert_eq!(head.game, HoyoGame::Genshin);
        let tail = pick_random_character(None, &mut || 0.9999999);
        assert_eq!(tail.game, HoyoGame::Zzz);
        assert_eq!(tail.name, "アンビー・デマラ");
        // rng が 1.0 を返しても末尾に丸める（原本の Math.min 相当）。
        let clamped = pick_random_character(Some(HoyoGame::Zzz), &mut || 1.0);
        assert_eq!(clamped.name, "アンビー・デマラ");
    }
}
