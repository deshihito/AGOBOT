//! 花札こいこい（2人・3局戦）の純粋ロジック。元: core/game/koikoi/koikoi.py
//!
//! 札は月（1〜12）×4枚の48枚。種別は 光／種／短冊／カス で、役判定に使う
//! 固有タグ（鶴・幕・月・雨・鳳凰・猪・蝶・鹿・盃など）を持つ。
//!
//! 役（主要役のみ）:
//! - 五光10 / 四光8（雨入りは7）/ 三光5（雨は含まない3枚）
//! - 猪鹿蝶5（種が1枚増えるごとに+1）
//! - 赤短5・青短5（短冊が1枚増えるごとに+1）
//! - 短冊5枚5（+1/枚）/ 種5枚5（+1/枚）/ カス10枚5（+1/枚）
//! - 月見5（月＋盃）/ 花見5（幕＋盃）
//!
//! 複数の役は合算する。
//!
//! 進行: 手札から1枚出す（同じ月の札が場にあれば取り、2枚あれば選ぶ、
//! 3枚あれば全部取る）→ 山から1枚めくって同じ処理 → 役が増えていたら
//! 「こいこい（続行）」か「勝負（確定）」を選ぶ。勝負で局終了。
//! 得点の倍加: 相手がこいこいしていたら×2、勝者の役点が7点以上でも×2
//! （両方なら×4）。手札が尽きたら、役のある側（両方あれば高得点側）が
//! その点数で局を取り、両方なければ流局。3局の合計点で勝敗を決める。
//! 場に同じ月が3枚配られた場合は配り直す。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Hikari,
    Tane,
    Tanzaku,
    Kasu,
}

impl Kind {
    pub fn value(self) -> i32 {
        match self {
            Kind::Hikari => 20,
            Kind::Tane => 10,
            Kind::Tanzaku => 5,
            Kind::Kasu => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tag {
    Crane,
    RedTan,
    BlueTan,
    Bird,
    Curtain,
    Butterfly,
    Boar,
    Moon,
    Sake,
    Deer,
    Rain,
    Phoenix,
}

#[derive(Debug, Clone, Copy)]
pub struct CardInfo {
    pub month: u8,
    pub kind: Kind,
    pub name: &'static str,
    pub tag: Option<Tag>,
}

pub const CARDS: &[CardInfo] = &[
    CardInfo {
        month: 1,
        kind: Kind::Hikari,
        name: "松に鶴",
        tag: Some(Tag::Crane),
    },
    CardInfo {
        month: 1,
        kind: Kind::Tanzaku,
        name: "松の赤短",
        tag: Some(Tag::RedTan),
    },
    CardInfo {
        month: 1,
        kind: Kind::Kasu,
        name: "松のカス",
        tag: None,
    },
    CardInfo {
        month: 1,
        kind: Kind::Kasu,
        name: "松のカス",
        tag: None,
    },
    CardInfo {
        month: 2,
        kind: Kind::Tane,
        name: "梅に鶯",
        tag: Some(Tag::Bird),
    },
    CardInfo {
        month: 2,
        kind: Kind::Tanzaku,
        name: "梅の赤短",
        tag: Some(Tag::RedTan),
    },
    CardInfo {
        month: 2,
        kind: Kind::Kasu,
        name: "梅のカス",
        tag: None,
    },
    CardInfo {
        month: 2,
        kind: Kind::Kasu,
        name: "梅のカス",
        tag: None,
    },
    CardInfo {
        month: 3,
        kind: Kind::Hikari,
        name: "桜に幕",
        tag: Some(Tag::Curtain),
    },
    CardInfo {
        month: 3,
        kind: Kind::Tanzaku,
        name: "桜の赤短",
        tag: Some(Tag::RedTan),
    },
    CardInfo {
        month: 3,
        kind: Kind::Kasu,
        name: "桜のカス",
        tag: None,
    },
    CardInfo {
        month: 3,
        kind: Kind::Kasu,
        name: "桜のカス",
        tag: None,
    },
    CardInfo {
        month: 4,
        kind: Kind::Tane,
        name: "藤に郭公",
        tag: None,
    },
    CardInfo {
        month: 4,
        kind: Kind::Tanzaku,
        name: "藤の短冊",
        tag: None,
    },
    CardInfo {
        month: 4,
        kind: Kind::Kasu,
        name: "藤のカス",
        tag: None,
    },
    CardInfo {
        month: 4,
        kind: Kind::Kasu,
        name: "藤のカス",
        tag: None,
    },
    CardInfo {
        month: 5,
        kind: Kind::Tane,
        name: "菖蒲に八橋",
        tag: None,
    },
    CardInfo {
        month: 5,
        kind: Kind::Tanzaku,
        name: "菖蒲の短冊",
        tag: None,
    },
    CardInfo {
        month: 5,
        kind: Kind::Kasu,
        name: "菖蒲のカス",
        tag: None,
    },
    CardInfo {
        month: 5,
        kind: Kind::Kasu,
        name: "菖蒲のカス",
        tag: None,
    },
    CardInfo {
        month: 6,
        kind: Kind::Tane,
        name: "牡丹に蝶",
        tag: Some(Tag::Butterfly),
    },
    CardInfo {
        month: 6,
        kind: Kind::Tanzaku,
        name: "牡丹の青短",
        tag: Some(Tag::BlueTan),
    },
    CardInfo {
        month: 6,
        kind: Kind::Kasu,
        name: "牡丹のカス",
        tag: None,
    },
    CardInfo {
        month: 6,
        kind: Kind::Kasu,
        name: "牡丹のカス",
        tag: None,
    },
    CardInfo {
        month: 7,
        kind: Kind::Tane,
        name: "萩に猪",
        tag: Some(Tag::Boar),
    },
    CardInfo {
        month: 7,
        kind: Kind::Tanzaku,
        name: "萩の短冊",
        tag: None,
    },
    CardInfo {
        month: 7,
        kind: Kind::Kasu,
        name: "萩のカス",
        tag: None,
    },
    CardInfo {
        month: 7,
        kind: Kind::Kasu,
        name: "萩のカス",
        tag: None,
    },
    CardInfo {
        month: 8,
        kind: Kind::Hikari,
        name: "芒に月",
        tag: Some(Tag::Moon),
    },
    CardInfo {
        month: 8,
        kind: Kind::Tane,
        name: "芒に雁",
        tag: None,
    },
    CardInfo {
        month: 8,
        kind: Kind::Kasu,
        name: "芒のカス",
        tag: None,
    },
    CardInfo {
        month: 8,
        kind: Kind::Kasu,
        name: "芒のカス",
        tag: None,
    },
    CardInfo {
        month: 9,
        kind: Kind::Tane,
        name: "菊に盃",
        tag: Some(Tag::Sake),
    },
    CardInfo {
        month: 9,
        kind: Kind::Tanzaku,
        name: "菊の青短",
        tag: Some(Tag::BlueTan),
    },
    CardInfo {
        month: 9,
        kind: Kind::Kasu,
        name: "菊のカス",
        tag: None,
    },
    CardInfo {
        month: 9,
        kind: Kind::Kasu,
        name: "菊のカス",
        tag: None,
    },
    CardInfo {
        month: 10,
        kind: Kind::Tane,
        name: "紅葉に鹿",
        tag: Some(Tag::Deer),
    },
    CardInfo {
        month: 10,
        kind: Kind::Tanzaku,
        name: "紅葉の青短",
        tag: Some(Tag::BlueTan),
    },
    CardInfo {
        month: 10,
        kind: Kind::Kasu,
        name: "紅葉のカス",
        tag: None,
    },
    CardInfo {
        month: 10,
        kind: Kind::Kasu,
        name: "紅葉のカス",
        tag: None,
    },
    CardInfo {
        month: 11,
        kind: Kind::Hikari,
        name: "雨（小野道風）",
        tag: Some(Tag::Rain),
    },
    CardInfo {
        month: 11,
        kind: Kind::Tane,
        name: "柳に燕",
        tag: None,
    },
    CardInfo {
        month: 11,
        kind: Kind::Tanzaku,
        name: "柳の短冊",
        tag: None,
    },
    CardInfo {
        month: 11,
        kind: Kind::Kasu,
        name: "柳のカス",
        tag: None,
    },
    CardInfo {
        month: 12,
        kind: Kind::Hikari,
        name: "桐に鳳凰",
        tag: Some(Tag::Phoenix),
    },
    CardInfo {
        month: 12,
        kind: Kind::Kasu,
        name: "桐のカス",
        tag: None,
    },
    CardInfo {
        month: 12,
        kind: Kind::Kasu,
        name: "桐のカス",
        tag: None,
    },
    CardInfo {
        month: 12,
        kind: Kind::Kasu,
        name: "桐のカス",
        tag: None,
    },
];

pub fn month_name(month: u8) -> &'static str {
    match month {
        1 => "松",
        2 => "梅",
        3 => "桜",
        4 => "藤",
        5 => "菖蒲",
        6 => "牡丹",
        7 => "萩",
        8 => "芒",
        9 => "菊",
        10 => "紅葉",
        11 => "雨",
        12 => "桐",
        _ => "",
    }
}

pub const TOTAL_ROUNDS: u32 = 3;

pub fn card_label(card_id: usize) -> String {
    let c = &CARDS[card_id];
    format!("{}月・{}", c.month, c.name)
}

/// 取り札から (得点, 役名リスト) を計算する純関数。
pub fn evaluate(cards: &[usize]) -> (i32, Vec<String>) {
    let kinds: Vec<Kind> = cards.iter().map(|&c| CARDS[c].kind).collect();
    let tags: Vec<Tag> = cards.iter().filter_map(|&c| CARDS[c].tag).collect();
    let has_tag = |t: Tag| tags.contains(&t);
    let months_tan: Vec<u8> = cards
        .iter()
        .filter(|&&c| CARDS[c].kind == Kind::Tanzaku)
        .map(|&c| CARDS[c].month)
        .collect();
    let count_kind = |k: Kind| kinds.iter().filter(|&&x| x == k).count() as i32;
    let hikari = count_kind(Kind::Hikari);
    let tane = count_kind(Kind::Tane);
    let tanzaku = count_kind(Kind::Tanzaku);
    let kasu = count_kind(Kind::Kasu);
    let mut points = 0;
    let mut yaku: Vec<String> = Vec::new();

    if hikari == 5 {
        points += 10;
        yaku.push("五光".to_string());
    } else if hikari == 4 {
        if has_tag(Tag::Rain) {
            points += 7;
            yaku.push("雨入り四光".to_string());
        } else {
            points += 8;
            yaku.push("四光".to_string());
        }
    } else if hikari == 3 && !has_tag(Tag::Rain) {
        points += 5;
        yaku.push("三光".to_string());
    }

    if has_tag(Tag::Boar) && has_tag(Tag::Butterfly) && has_tag(Tag::Deer) {
        let value = 5 + (tane - 3).max(0);
        points += value;
        yaku.push(format!("猪鹿蝶（{value}点）"));
    } else if tane >= 5 {
        let value = 5 + (tane - 5);
        points += value;
        yaku.push(format!("種（{value}点）"));
    }

    let has_tag_month = |t: Tag, m: u8| {
        cards
            .iter()
            .any(|&c| CARDS[c].tag == Some(t) && CARDS[c].month == m)
    };
    if [1u8, 2, 3].iter().all(|&m| months_tan.contains(&m))
        && [1u8, 2, 3].iter().all(|&m| has_tag_month(Tag::RedTan, m))
    {
        let value = 5 + (tanzaku - 3).max(0);
        points += value;
        yaku.push(format!("赤短（{value}点）"));
    }
    if [6u8, 9, 10].iter().all(|&m| has_tag_month(Tag::BlueTan, m)) {
        let value = 5 + (tanzaku - 3).max(0);
        points += value;
        yaku.push(format!("青短（{value}点）"));
    }
    if tanzaku >= 5 {
        let value = 5 + (tanzaku - 5);
        points += value;
        yaku.push(format!("短冊（{value}点）"));
    }
    if kasu >= 10 {
        let value = 5 + (kasu - 10);
        points += value;
        yaku.push(format!("カス（{value}点）"));
    }
    if has_tag(Tag::Moon) && has_tag(Tag::Sake) {
        points += 5;
        yaku.push("月見".to_string());
    }
    if has_tag(Tag::Curtain) && has_tag(Tag::Sake) {
        points += 5;
        yaku.push("花見".to_string());
    }
    (points, yaku)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Play,
    ChooseHandCapture,
    Draw,
    ChooseDrawCapture,
    Decision,
    RoundEnd,
    MatchEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundResult {
    pub winner: Option<u64>,
    pub base_points: i32,
    pub multiplier: i32,
    pub gained: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pending {
    Capture {
        source: usize,
        candidates: Vec<usize>,
        after: After,
    },
    Decision {
        points: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    Draw,
    Decision,
}

/// play_hand / choose_capture / decide の返り値（Python版の dict イベント相当）。
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub played: Option<usize>,
    pub drawn: Option<usize>,
    pub phase: Phase,
    pub points: Option<i32>,
    pub yaku: Vec<String>,
    pub round_result: Option<RoundResult>,
    pub next: Option<u64>,
    pub koikoi: Option<bool>,
}

impl Event {
    fn new(played: Option<usize>) -> Self {
        Self {
            played,
            drawn: None,
            phase: Phase::Play,
            points: None,
            yaku: Vec::new(),
            round_result: None,
            next: None,
            koikoi: None,
        }
    }
}

/// 3局戦の対局状態機械。配線側から操作する。
#[derive(Debug)]
pub struct KoikoiMatch {
    pub players: [u64; 2],
    pub scores: HashMap<u64, i32>,
    pub round_no: u32,
    pub match_winner: Option<u64>,
    pub dealer: u64,
    pub hands: HashMap<u64, Vec<usize>>,
    pub field: Vec<usize>,
    pub deck: Vec<usize>,
    pub captured: HashMap<u64, Vec<usize>>,
    pub koikoi_counts: HashMap<u64, u32>,
    pub checked_points: HashMap<u64, i32>,
    pub current: u64,
    pub phase: Phase,
    pending: Option<Pending>,
    pub round_over: bool,
    pub round_result: Option<RoundResult>,
}

impl KoikoiMatch {
    pub fn new<R: Rng>(player_ids: [u64; 2], rng: &mut R) -> Self {
        let mut m = Self {
            players: player_ids,
            scores: player_ids.iter().map(|&p| (p, 0)).collect(),
            round_no: 0,
            match_winner: None,
            dealer: player_ids[0],
            hands: HashMap::new(),
            field: Vec::new(),
            deck: Vec::new(),
            captured: HashMap::new(),
            koikoi_counts: HashMap::new(),
            checked_points: HashMap::new(),
            current: player_ids[0],
            phase: Phase::Play,
            pending: None,
            round_over: false,
            round_result: None,
        };
        m.start_round(rng);
        m
    }

    pub fn start_round<R: Rng>(&mut self, rng: &mut R) {
        self.round_no += 1;
        let dealer = self.players[((self.round_no - 1) % 2) as usize];
        self.dealer = dealer;
        loop {
            // 場に同じ月が3枚なら配り直し
            let mut deck: Vec<usize> = (0..48).collect();
            deck.shuffle(rng);
            let mut hands: HashMap<u64, Vec<usize>> =
                self.players.iter().map(|&p| (p, Vec::new())).collect();
            for _ in 0..8 {
                for pid in self.players {
                    hands.get_mut(&pid).unwrap().push(deck.pop().unwrap());
                }
            }
            let field: Vec<usize> = (0..8).map(|_| deck.pop().unwrap()).collect();
            let mut counts: HashMap<u8, usize> = HashMap::new();
            for &c in &field {
                *counts.entry(CARDS[c].month).or_insert(0) += 1;
            }
            if *counts.values().max().unwrap_or(&0) < 3 {
                self.hands = hands;
                self.field = field;
                self.deck = deck;
                break;
            }
        }
        self.captured = self.players.iter().map(|&p| (p, Vec::new())).collect();
        self.koikoi_counts = self.players.iter().map(|&p| (p, 0)).collect();
        self.checked_points = self.players.iter().map(|&p| (p, 0)).collect();
        self.current = dealer;
        self.phase = Phase::Play;
        self.pending = None;
        self.round_over = false;
        self.round_result = None;
    }

    pub fn opponent(&self, player: u64) -> u64 {
        if player == self.players[0] {
            self.players[1]
        } else {
            self.players[0]
        }
    }

    fn field_matches(&self, card_id: usize) -> Vec<usize> {
        let month = CARDS[card_id].month;
        self.field
            .iter()
            .cloned()
            .filter(|&c| CARDS[c].month == month)
            .collect()
    }

    /// 手札を1枚出す。取り札の選択が必要なら phase=ChooseHandCapture。
    pub fn play_hand(&mut self, player: u64, card_id: usize) -> Result<Event, String> {
        if self.phase != Phase::Play || player != self.current {
            return Err("今は出せません".to_string());
        }
        if !self.hands[&player].contains(&card_id) {
            return Err("その札は手札にありません".to_string());
        }
        let hand = self.hands.get_mut(&player).unwrap();
        hand.retain(|&c| c != card_id);
        let matches = self.field_matches(card_id);
        let mut event = Event::new(Some(card_id));
        if matches.len() == 2 {
            self.phase = Phase::ChooseHandCapture;
            self.pending = Some(Pending::Capture {
                source: card_id,
                candidates: matches,
                after: After::Draw,
            });
            event.phase = self.phase;
            return Ok(event);
        }
        self.resolve_placement(player, card_id, matches.first().cloned());
        Ok(self.draw_step(player, event))
    }

    /// 2枚から1枚取る選択を解決し、次の段階へ進める。
    pub fn choose_capture(&mut self, player: u64, card_id: usize) -> Result<Event, String> {
        if !matches!(
            self.phase,
            Phase::ChooseHandCapture | Phase::ChooseDrawCapture
        ) || player != self.current
        {
            return Err("今は選べません".to_string());
        }
        let Some(Pending::Capture {
            source,
            candidates,
            after,
        }) = self.pending.take()
        else {
            return Err("今は選べません".to_string());
        };
        if !candidates.contains(&card_id) {
            self.pending = Some(Pending::Capture {
                source,
                candidates,
                after,
            });
            return Err("その札は取れません".to_string());
        }
        self.take(player, source, card_id);
        match after {
            After::Draw => Ok(self.draw_step(player, Event::new(Some(source)))),
            After::Decision => Ok(self.after_draw(player, Event::new(Some(source)))),
        }
    }

    fn resolve_placement(&mut self, player: u64, card_id: usize, take_id: Option<usize>) {
        match take_id {
            None => self.field.push(card_id),
            Some(t) => self.take(player, card_id, t),
        }
    }

    /// 2枚（同月ペア）を取り札へ。場に同月が3枚ある場合は全部取る。
    fn take(&mut self, player: u64, card_a: usize, card_b: usize) {
        let month = CARDS[card_a].month;
        let same: Vec<usize> = self
            .field
            .iter()
            .cloned()
            .filter(|&c| CARDS[c].month == month)
            .collect();
        self.captured.get_mut(&player).unwrap().push(card_a);
        if same.len() >= 3 {
            for c in same {
                self.field.retain(|&x| x != c);
                self.captured.get_mut(&player).unwrap().push(c);
            }
        } else {
            self.field.retain(|&x| x != card_b);
            self.captured.get_mut(&player).unwrap().push(card_b);
        }
    }

    /// 山から1枚めくり、場と合わせる。
    fn draw_step(&mut self, player: u64, mut event: Event) -> Event {
        self.phase = Phase::Draw;
        let drawn = self.deck.pop().unwrap();
        event.drawn = Some(drawn);
        let matches = self.field_matches(drawn);
        if matches.len() == 2 {
            self.phase = Phase::ChooseDrawCapture;
            self.pending = Some(Pending::Capture {
                source: drawn,
                candidates: matches,
                after: After::Decision,
            });
            event.phase = self.phase;
            return event;
        }
        if let Some(&first) = matches.first() {
            self.take(player, drawn, first);
        } else {
            self.field.push(drawn);
        }
        self.after_draw(player, event)
    }

    /// 役の増加チェック→（あれば）こいこい判断、無ければ手番交代か局終了。
    fn after_draw(&mut self, player: u64, mut event: Event) -> Event {
        let (points, yaku) = evaluate(&self.captured[&player]);
        event.points = Some(points);
        event.yaku = yaku.clone();
        if points > self.checked_points[&player] && points > 0 {
            self.phase = Phase::Decision;
            self.pending = Some(Pending::Decision { points });
            event.phase = Phase::Decision;
            return event;
        }
        self.next_turn_or_finish(&mut event);
        event.phase = self.phase;
        event
    }

    /// こいこい/勝負の判断。勝負なら局終了し得点を確定する。
    pub fn decide(&mut self, player: u64, koikoi: bool) -> Result<Event, String> {
        if self.phase != Phase::Decision || player != self.current {
            return Err("今は判断できません".to_string());
        }
        let Some(Pending::Decision { points }) = self.pending.take() else {
            return Err("今は判断できません".to_string());
        };
        let mut event = Event::new(None);
        event.koikoi = Some(koikoi);
        event.points = Some(points);
        if koikoi {
            *self.koikoi_counts.get_mut(&player).unwrap() += 1;
            *self.checked_points.get_mut(&player).unwrap() = points;
            self.advance(&mut event);
        } else {
            self.finish_round(Some(player), points, &mut event);
        }
        event.phase = self.phase;
        Ok(event)
    }

    fn next_turn_or_finish(&mut self, event: &mut Event) {
        if self.hands[&self.players[0]].is_empty() && self.hands[&self.players[1]].is_empty() {
            // 手札が尽きた: 役のある側（高得点側）が取る。両方無ければ流局
            let (p0, _) = evaluate(&self.captured[&self.players[0]]);
            let (p1, _) = evaluate(&self.captured[&self.players[1]]);
            if (p0 == 0 && p1 == 0) || p0 == p1 {
                // 両方役なし、または同点は流局
                self.finish_round(None, 0, event);
            } else {
                let winner = if p0 > p1 {
                    self.players[0]
                } else {
                    self.players[1]
                };
                self.finish_round(Some(winner), p0.max(p1), event);
            }
            return;
        }
        self.advance(event);
    }

    fn advance(&mut self, event: &mut Event) {
        self.current = self.opponent(self.current);
        self.phase = Phase::Play;
        event.next = Some(self.current);
    }

    fn finish_round(&mut self, winner: Option<u64>, base_points: i32, event: &mut Event) {
        self.round_over = true;
        self.phase = Phase::RoundEnd;
        let mut gained = 0;
        let mut multiplier = 1;
        if let Some(w) = winner {
            let loser = self.opponent(w);
            if self.koikoi_counts[&loser] >= 1 {
                multiplier *= 2;
            }
            if base_points >= 7 {
                multiplier *= 2;
            }
            gained = base_points * multiplier;
            *self.scores.get_mut(&w).unwrap() += gained;
        }
        let result = RoundResult {
            winner,
            base_points,
            multiplier,
            gained,
        };
        self.round_result = Some(result.clone());
        event.round_result = Some(result);
        if self.round_no >= TOTAL_ROUNDS {
            let (s0, s1) = (self.scores[&self.players[0]], self.scores[&self.players[1]]);
            self.match_winner = if s0 == s1 {
                None
            } else if s0 > s1 {
                Some(self.players[0])
            } else {
                Some(self.players[1])
            };
            self.phase = Phase::MatchEnd;
        } else {
            self.phase = Phase::RoundEnd;
        }
    }
}

// ---------------------------------------------------------------------- CPU

/// その手で取る場合の見込み値（取る札の価値＋役の伸び）。
fn capture_gain(state: &KoikoiMatch, player: u64, hand_card: usize, take_id: Option<usize>) -> f64 {
    let mut gained = vec![hand_card];
    if let Some(t) = take_id {
        gained.push(t);
    }
    let (before, _) = evaluate(&state.captured[&player]);
    let mut after_cards = state.captured[&player].clone();
    after_cards.extend(gained.iter().cloned());
    let (after, _) = evaluate(&after_cards);
    let kind_sum: i32 = gained.iter().map(|&c| CARDS[c].kind.value()).sum();
    kind_sum as f64 + (after - before) as f64 * 8.0
}

/// CPU の手札選択（決定的）。取れる手を優先し、無ければ最も価値の低い札を捨てる。
pub fn cpu_choose_play(state: &KoikoiMatch, player: u64) -> usize {
    let hand = &state.hands[&player];
    let mut best_card: Option<usize> = None;
    let mut best_gain = -1.0f64;
    for &card in hand {
        let matches = state.field_matches(card);
        if !matches.is_empty() {
            let gain = matches
                .iter()
                .map(|&m| capture_gain(state, player, card, Some(m)))
                .fold(f64::NEG_INFINITY, f64::max);
            if gain > best_gain {
                best_card = Some(card);
                best_gain = gain;
            }
        }
    }
    if let Some(c) = best_card {
        return c;
    }
    // 取れない: 場に同月が無いカス→短冊→種→光の順で価値の低いものから
    let discard_key = |card: usize| {
        let month_on_field = state
            .field
            .iter()
            .any(|&c| CARDS[c].month == CARDS[card].month);
        (
            CARDS[card].kind.value(),
            if month_on_field { 1 } else { 0 },
            card,
        )
    };
    *hand.iter().min_by_key(|&&c| discard_key(c)).unwrap()
}

pub fn cpu_choose_capture(_state: &KoikoiMatch, _player: u64, candidates: &[usize]) -> usize {
    *candidates
        .iter()
        .max_by_key(|&&c| (CARDS[c].kind.value(), c))
        .unwrap()
}

/// こいこいするなら true。点が高い・残り手札が少ないときは勝負する。
pub fn cpu_decide(state: &KoikoiMatch, player: u64, points: i32) -> bool {
    if points >= 6 {
        return false;
    }
    let remaining_turns = state.hands[&player].len();
    if remaining_turns <= 1 {
        return false;
    }
    points <= 4
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(1234)
    }

    /// カードIDを (月, 種別) から引く（最初に見つかったもの）
    fn find(month: u8, kind: Kind) -> usize {
        CARDS
            .iter()
            .position(|c| c.month == month && c.kind == kind)
            .unwrap()
    }

    fn find_tag(tag: Tag) -> usize {
        CARDS.iter().position(|c| c.tag == Some(tag)).unwrap()
    }

    #[test]
    fn card_table_is_48() {
        assert_eq!(CARDS.len(), 48);
        assert_eq!(card_label(0), "1月・松に鶴");
        assert_eq!(month_name(11), "雨");
    }

    #[test]
    fn evaluate_gokou_and_shikou() {
        let hikari: Vec<usize> = CARDS
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == Kind::Hikari)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(hikari.len(), 5);
        let (pts, yaku) = evaluate(&hikari);
        assert_eq!(pts, 10);
        assert_eq!(yaku, vec!["五光".to_string()]);

        // 雨を除く4光 = 四光8
        let four: Vec<usize> = hikari
            .iter()
            .cloned()
            .filter(|&i| CARDS[i].tag != Some(Tag::Rain))
            .collect();
        let (pts, yaku) = evaluate(&four);
        assert_eq!(pts, 8);
        assert_eq!(yaku, vec!["四光".to_string()]);

        // 雨入り4光 = 7
        let four_rain: Vec<usize> = hikari
            .iter()
            .cloned()
            .filter(|&i| i != find_tag(Tag::Phoenix))
            .collect();
        let (pts, yaku) = evaluate(&four_rain);
        assert_eq!(pts, 7);
        assert_eq!(yaku, vec!["雨入り四光".to_string()]);

        // 雨を含む3光は三光にならない
        let three_rain: Vec<usize> = vec![
            find_tag(Tag::Rain),
            find_tag(Tag::Crane),
            find_tag(Tag::Moon),
        ];
        let (pts, yaku) = evaluate(&three_rain);
        assert_eq!(pts, 0);
        assert!(yaku.is_empty());
    }

    #[test]
    fn evaluate_inoshikachou_with_extra_tane() {
        let mut cards = vec![
            find_tag(Tag::Boar),
            find_tag(Tag::Butterfly),
            find_tag(Tag::Deer),
        ];
        let (pts, yaku) = evaluate(&cards);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["猪鹿蝶（5点）".to_string()]);
        // 種が増えると+1
        cards.push(find(2, Kind::Tane)); // 梅に鶯
        let (pts, yaku) = evaluate(&cards);
        assert_eq!(pts, 6);
        assert_eq!(yaku, vec!["猪鹿蝶（6点）".to_string()]);
    }

    #[test]
    fn evaluate_akatan_aotan() {
        let red: Vec<usize> = [1u8, 2, 3]
            .iter()
            .map(|&m| find(m, Kind::Tanzaku))
            .collect();
        let (pts, yaku) = evaluate(&red);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["赤短（5点）".to_string()]);

        let blue: Vec<usize> = [6u8, 9, 10]
            .iter()
            .map(|&m| find(m, Kind::Tanzaku))
            .collect();
        let (pts, yaku) = evaluate(&blue);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["青短（5点）".to_string()]);
    }

    #[test]
    fn evaluate_tsukimi_hanami() {
        let sake = find_tag(Tag::Sake);
        let (pts, yaku) = evaluate(&[find_tag(Tag::Moon), sake]);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["月見".to_string()]);
        let (pts, yaku) = evaluate(&[find_tag(Tag::Curtain), sake]);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["花見".to_string()]);
    }

    #[test]
    fn evaluate_kasu_threshold() {
        let kasu: Vec<usize> = CARDS
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == Kind::Kasu)
            .map(|(i, _)| i)
            .take(10)
            .collect();
        let (pts, yaku) = evaluate(&kasu);
        assert_eq!(pts, 5);
        assert_eq!(yaku, vec!["カス（5点）".to_string()]);
        let (pts, _) = evaluate(&kasu[..9]);
        assert_eq!(pts, 0);
    }

    #[test]
    fn new_match_deals_8_each() {
        let mut r = rng();
        let m = KoikoiMatch::new([100, 200], &mut r);
        assert_eq!(m.round_no, 1);
        assert_eq!(m.dealer, 100);
        assert_eq!(m.current, 100);
        assert_eq!(m.hands[&100].len(), 8);
        assert_eq!(m.hands[&200].len(), 8);
        assert_eq!(m.field.len(), 8);
        assert_eq!(m.deck.len(), 24);
        // 場に同じ月3枚が無い（配り直しルール）
        let mut counts: HashMap<u8, usize> = HashMap::new();
        for &c in &m.field {
            *counts.entry(CARDS[c].month).or_insert(0) += 1;
        }
        assert!(*counts.values().max().unwrap() < 3);
        // 全48枚が重複なく配られている
        let mut all: Vec<usize> = Vec::new();
        all.extend(&m.hands[&100]);
        all.extend(&m.hands[&200]);
        all.extend(&m.field);
        all.extend(&m.deck);
        all.sort();
        assert_eq!(all, (0..48).collect::<Vec<_>>());
    }

    #[test]
    fn play_hand_rejects_wrong_turn_and_missing_card() {
        let mut r = rng();
        let mut m = KoikoiMatch::new([100, 200], &mut r);
        let not_in_hand = (0..48).find(|c| !m.hands[&100].contains(c)).unwrap();
        assert_eq!(
            m.play_hand(200, m.hands[&200][0]).unwrap_err(),
            "今は出せません"
        );
        assert_eq!(
            m.play_hand(100, not_in_hand).unwrap_err(),
            "その札は手札にありません"
        );
    }

    #[test]
    fn cpu_full_round_simulation() {
        // CPU同士で1局回し、状態機械が破綻しない（局が終わる）ことを確認
        let mut r = rng();
        let mut m = KoikoiMatch::new([100, 200], &mut r);
        let mut steps = 0;
        while !m.round_over && steps < 500 {
            steps += 1;
            let player = m.current;
            match m.phase {
                Phase::Play => {
                    let card = cpu_choose_play(&m, player);
                    m.play_hand(player, card).unwrap();
                }
                Phase::ChooseHandCapture | Phase::ChooseDrawCapture => {
                    let Some(Pending::Capture { candidates, .. }) = &m.pending else {
                        panic!("capture pending missing");
                    };
                    let pick = cpu_choose_capture(&m, player, candidates);
                    m.choose_capture(player, pick).unwrap();
                }
                Phase::Decision => {
                    let Some(Pending::Decision { points }) = &m.pending else {
                        panic!("decision pending missing");
                    };
                    let go = cpu_decide(&m, player, *points);
                    m.decide(player, go).unwrap();
                }
                _ => panic!("unexpected phase {:?}", m.phase),
            }
        }
        assert!(m.round_over, "round did not finish in {steps} steps");
        assert!(matches!(m.phase, Phase::RoundEnd | Phase::MatchEnd));
        if let Some(result) = &m.round_result {
            if let Some(w) = result.winner {
                assert_eq!(m.scores[&w], result.gained);
                assert_eq!(result.gained, result.base_points * result.multiplier);
            }
        }
    }

    #[test]
    fn cpu_decide_rules() {
        let mut r = rng();
        let mut m = KoikoiMatch::new([100, 200], &mut r);
        assert!(!cpu_decide(&m, 100, 6)); // 6点以上は勝負
        assert!(cpu_decide(&m, 100, 4)); // 手札8枚・4点ならこいこい
        assert!(!cpu_decide(&m, 100, 5)); // 5点は勝負
        m.hands.get_mut(&100).unwrap().truncate(1);
        assert!(!cpu_decide(&m, 100, 3)); // 残り1枚なら勝負
    }
}
