//! 常設グローバルVCルームの「テーマ」（話の話題）のプールと日替わり決定。
//!
//! 常設ルームはテーマを定期的に変えられる。自動テーマのルームは JST の日付が
//! 変わるたびに、このプールからその日そのルームのテーマを決める。決定は
//! ルーム名と日付だけから決まる純粋関数なので、再起動しても同じ日は同じ
//! テーマになり、ルームごとに違うテーマが割り当たる。
//!
//! プールは言語ごとに用意し、並び順（＝回り順）は全言語でそろえてある。
//! そのため同じ日・同じルームなら、言語が違っても「同じ話題」が選ばれる。
//! ルームの言語は RoomConfig.language（作成サーバーの言語設定）を使う。

use std::collections::HashMap;

#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateTimedelta {
    total_us: i128,
}
impl __XlateTimedelta {
    fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    fn from_parts(
        days: i64,
        seconds: i64,
        microseconds: i64,
        milliseconds: i64,
        minutes: i64,
        hours: i64,
        weeks: i64,
    ) -> Self {
        Self {
            total_us: (weeks as i128) * 604_800_000_000
                + (days as i128) * 86_400_000_000
                + (hours as i128) * 3_600_000_000
                + (minutes as i128) * 60_000_000
                + (seconds as i128) * 1_000_000
                + (milliseconds as i128) * 1_000
                + (microseconds as i128),
        }
    }
    fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us + rhs.total_us,
        }
    }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us - rhs.total_us,
        }
    }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            total_us: -self.total_us,
        }
    }
}
impl std::fmt::Display for __XlateTimedelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.total_us.div_euclid(86_400_000_000);
        let rem = self.total_us.rem_euclid(86_400_000_000);
        let secs = rem / 1_000_000;
        let us = rem % 1_000_000;
        let hh = secs / 3600;
        let mm = (secs % 3600) / 60;
        let ss = secs % 60;
        if d != 0 {
            let unit = if d == 1 || d == -1 { "day" } else { "days" };
            if us != 0 {
                write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us)
            } else {
                write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss)
            }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDate {
    year: i64,
    month: i64,
    day: i64,
}
impl __XlateDate {
    fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            __xlate_raise("ValueError", "date out of range".to_string());
        }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if day < 1 || day > dim {
            __xlate_raise("ValueError", "day is out of range for month".to_string());
        }
        Self { year, month, day }
    }
    fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 {
            __xlate_raise("OverflowError", "date value out of range".to_string());
        }
        let z = ord + 305;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let y = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta {
        __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0)
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() + rhs.days())
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() - rhs.days())
    }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/vc/globalvc/themes.py:16:0)

pub fn __data_THEME_POOL() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "好きな食べ物",
            "最近ハマっていること",
            "旅行の思い出",
            "子供の頃の夢",
            "おすすめの映画・ドラマ",
            "休日の過ごし方",
            "最近買ってよかったもの",
            "好きな音楽",
            "地元自慢",
            "今週の小さな幸せ",
            "もし宝くじが当たったら",
            "好きなゲーム",
            "最近気になったニュース",
            "得意料理・好きな料理",
            "会ってみたい有名人",
            "今年の目標",
            "好きな季節とその理由",
            "懐かしい遊び",
            "最近笑ったこと",
            "おすすめの本・漫画",
            "好きな動物・ペットの話",
            "行ってみたい場所",
            "学生時代の思い出",
            "最近見た夢",
            "好きなアニメ",
            "無人島に持っていくなら",
            "最近挑戦したこと",
            "好きな飲み物",
            "自分へのご褒美",
            "懐かしい番組・アニメ",
            "好きな匂い・音",
            "タイムマシンで行きたい時代",
            "好きなスポーツ",
            "よく見る動画・配信",
            "給食の思い出",
            "最近のやらかし",
            "おすすめのお店",
            "好きな色・ファッション",
            "宝物・大事なもの",
            "もし一日だけ何でもできたら",
        )
    })
}

pub fn pool_for(lang: Option<String>) -> Vec<String> {
    THEME_POOLS.get(
        {
            let __v = (lang).clone();
            if __v.is_some() {
                __v
            } else {
                "ja"
            }
        },
        __data_THEME_POOL(),
    )
}

// UNIMPLEMENTED: function `theme_day` has unannotated parameter(s): now (core/vc/globalvc/themes.py:369:0)

pub fn _room_offset(room_name: String) -> i64 {
    let mut digest = hashlib.md5(room_name.as_bytes().to_vec()).digest();
    int.from_bytes(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"), "big")
}

// UNIMPLEMENTED: function `theme_for` has unannotated parameter(s): day (core/vc/globalvc/themes.py:383:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut THEME_POOLS: HashMap<String, Vec<String>> = HashMap::from([
            ("ja".to_string(), __data_THEME_POOL()),
            (
                "en".to_string(),
                (
                    "Favorite foods",
                    "What you're into lately",
                    "Travel memories",
                    "Childhood dreams",
                    "Movie & show recommendations",
                    "How you spend your days off",
                    "Best recent purchases",
                    "Favorite music",
                    "Brag about your hometown",
                    "A small happiness from this week",
                    "If you won the lottery",
                    "Favorite games",
                    "News that caught your eye",
                    "Your signature dish / favorite food to cook",
                    "A celebrity you'd like to meet",
                    "Your goals for this year",
                    "Favorite season, and why",
                    "Nostalgic games from childhood",
                    "Something that made you laugh recently",
                    "Book & manga recommendations",
                    "Favorite animals / pet stories",
                    "Places you'd love to visit",
                    "School-day memories",
                    "A dream you had recently",
                    "Favorite anime",
                    "What you'd take to a deserted island",
                    "Something you tried recently",
                    "Favorite drinks",
                    "Treats you give yourself",
                    "Nostalgic TV shows & anime",
                    "Favorite smells & sounds",
                    "Which era you'd visit with a time machine",
                    "Favorite sports",
                    "Videos & streams you watch a lot",
                    "School lunch memories",
                    "A recent blunder",
                    "Shop & restaurant recommendations",
                    "Favorite colors & fashion",
                    "Treasures & things you cherish",
                    "If you could do anything for one day",
                ),
            ),
            (
                "zh".to_string(),
                (
                    "喜欢的食物",
                    "最近沉迷的事情",
                    "旅行的回忆",
                    "小时候的梦想",
                    "推荐的电影·电视剧",
                    "休息日怎么过",
                    "最近买了很满意的东西",
                    "喜欢的音乐",
                    "家乡自豪",
                    "本周的小幸福",
                    "如果中了彩票",
                    "喜欢的游戏",
                    "最近在意的新闻",
                    "拿手菜·喜欢的料理",
                    "想见的名人",
                    "今年的目标",
                    "喜欢的季节和理由",
                    "怀念的童年游戏",
                    "最近笑过的事情",
                    "推荐的书·漫画",
                    "喜欢的动物·宠物的话题",
                    "想去的地方",
                    "学生时代的回忆",
                    "最近做过的梦",
                    "喜欢的动画",
                    "去无人岛要带的东西",
                    "最近挑战的事情",
                    "喜欢的饮品",
                    "给自己的奖励",
                    "怀念的节目·动画",
                    "喜欢的气味·声音",
                    "坐时光机想去的时代",
                    "喜欢的运动",
                    "常看的视频·直播",
                    "学校午餐的回忆",
                    "最近的糗事",
                    "推荐的店铺",
                    "喜欢的颜色·时尚",
                    "宝贝·珍视的东西",
                    "如果有一天可以做任何事",
                ),
            ),
            (
                "ko".to_string(),
                (
                    "좋아하는 음식",
                    "요즘 빠져 있는 것",
                    "여행 추억",
                    "어릴 적 꿈",
                    "추천 영화·드라마",
                    "휴일 보내는 법",
                    "최근 잘 산 물건",
                    "좋아하는 음악",
                    "우리 동네 자랑",
                    "이번 주의 작은 행복",
                    "복권에 당첨된다면",
                    "좋아하는 게임",
                    "최근 눈에 띈 뉴스",
                    "자신 있는 요리·좋아하는 요리",
                    "만나고 싶은 유명인",
                    "올해의 목표",
                    "좋아하는 계절과 그 이유",
                    "그리운 어린 시절 놀이",
                    "최근 웃었던 일",
                    "추천 책·만화",
                    "좋아하는 동물·반려동물 이야기",
                    "가보고 싶은 곳",
                    "학창 시절 추억",
                    "최근 꾼 꿈",
                    "좋아하는 애니메이션",
                    "무인도에 가져갈 것",
                    "최근 도전한 것",
                    "좋아하는 음료",
                    "나를 위한 선물",
                    "그리운 방송·애니메이션",
                    "좋아하는 향기·소리",
                    "타임머신으로 가고 싶은 시대",
                    "좋아하는 스포츠",
                    "자주 보는 영상·방송",
                    "급식 추억",
                    "최근의 실수",
                    "추천 가게",
                    "좋아하는 색·패션",
                    "보물·소중한 것",
                    "하루만 뭐든 할 수 있다면",
                ),
            ),
            (
                "id".to_string(),
                (
                    "Makanan favorit",
                    "Yang lagi kamu tekuni akhir-akhir ini",
                    "Kenangan perjalanan",
                    "Impian masa kecil",
                    "Rekomendasi film & drama",
                    "Cara menghabiskan hari libur",
                    "Barang terbaik yang dibeli belakangan ini",
                    "Musik favorit",
                    "Banggakan kampung halamanmu",
                    "Kebahagiaan kecil minggu ini",
                    "Kalau menang lotre",
                    "Game favorit",
                    "Berita yang menarik perhatianmu belakangan ini",
                    "Masakan andalan / masakan favorit",
                    "Selebriti yang ingin kamu temui",
                    "Target tahun ini",
                    "Musim favorit dan alasannya",
                    "Permainan masa kecil yang bikin nostalgia",
                    "Hal yang membuatmu tertawa belakangan ini",
                    "Rekomendasi buku & manga",
                    "Hewan favorit / cerita hewan peliharaan",
                    "Tempat yang ingin dikunjungi",
                    "Kenangan masa sekolah",
                    "Mimpi yang kamu alami belakangan ini",
                    "Anime favorit",
                    "Barang yang akan dibawa ke pulau terpencil",
                    "Hal baru yang kamu coba belakangan ini",
                    "Minuman favorit",
                    "Hadiah untuk diri sendiri",
                    "Acara TV & anime nostalgia",
                    "Aroma & suara favorit",
                    "Era yang ingin dikunjungi dengan mesin waktu",
                    "Olahraga favorit",
                    "Video & siaran yang sering kamu tonton",
                    "Kenangan makan siang di sekolah",
                    "Kecerobohan belakangan ini",
                    "Rekomendasi toko & restoran",
                    "Warna & fashion favorit",
                    "Harta berharga / barang kesayangan",
                    "Kalau bisa melakukan apa saja selama sehari",
                ),
            ),
            (
                "th".to_string(),
                (
                    "อาหารที่ชอบ",
                    "สิ่งที่กำลังอินในช่วงนี้",
                    "ความทรงจำการท่องเที่ยว",
                    "ความฝันตอนเด็ก",
                    "หนัง·ซีรีส์แนะนำ",
                    "วิธีใช้วันหยุด",
                    "ของที่ซื้อแล้วประทับใจช่วงนี้",
                    "เพลงที่ชอบ",
                    "อวดบ้านเกิด",
                    "ความสุขเล็ก ๆ ในสัปดาห์นี้",
                    "ถ้าถูกลอตเตอรี่",
                    "เกมที่ชอบ",
                    "ข่าวที่สนใจช่วงนี้",
                    "เมนูถนัด·อาหารที่ชอบ",
                    "คนดังที่อยากเจอ",
                    "เป้าหมายปีนี้",
                    "ฤดูที่ชอบและเหตุผล",
                    "การละเล่นในความทรงจำ",
                    "เรื่องที่ทำให้หัวเราะช่วงนี้",
                    "หนังสือ·มังงะแนะนำ",
                    "สัตว์ที่ชอบ·เรื่องสัตว์เลี้ยง",
                    "สถานที่ที่อยากไป",
                    "ความทรงจำสมัยเรียน",
                    "ฝันที่เห็นช่วงนี้",
                    "อนิเมะที่ชอบ",
                    "ของที่จะพาไปเกาะร้าง",
                    "สิ่งที่ท้าทายช่วงนี้",
                    "เครื่องดื่มที่ชอบ",
                    "รางวัลให้ตัวเอง",
                    "รายการ·อนิเมะในความทรงจำ",
                    "กลิ่น·เสียงที่ชอบ",
                    "ยุคที่อยากไปด้วยไทม์แมชชีน",
                    "กีฬาที่ชอบ",
                    "วิดีโอ·ไลฟ์ที่ดูบ่อย",
                    "ความทรงจำอาหารกลางวันโรงเรียน",
                    "เรื่องพลาด ๆ ช่วงนี้",
                    "ร้านแนะนำ",
                    "สี·แฟชั่นที่ชอบ",
                    "สมบัติ·ของสำคัญ",
                    "ถ้ามีหนึ่งวันทำอะไรก็ได้",
                ),
            ),
            (
                "ar".to_string(),
                (
                    "الأطعمة المفضلة",
                    "ما أنت مهتم به مؤخرًا",
                    "ذكريات السفر",
                    "أحلام الطفولة",
                    "أفلام ومسلسلات موصى بها",
                    "كيف تقضي أيام العطلة",
                    "أفضل ما اشتريته مؤخرًا",
                    "الموسيقى المفضلة",
                    "افتخر بمسقط رأسك",
                    "سعادة صغيرة من هذا الأسبوع",
                    "لو فزت باليانصيب",
                    "الألعاب المفضلة",
                    "أخبار لفتت انتباهك مؤخرًا",
                    "طبقك المميز / طعامك المفضل",
                    "مشهور تود مقابلته",
                    "أهدافك لهذا العام",
                    "فصلك المفضل ولماذا",
                    "ألعاب طفولة تبعث الحنين",
                    "شيء أضحكك مؤخرًا",
                    "كتب ومانغا موصى بها",
                    "حيواناتك المفضلة / قصص الحيوانات الأليفة",
                    "أماكن تود زيارتها",
                    "ذكريات أيام الدراسة",
                    "حلم رأيته مؤخرًا",
                    "الأنمي المفضل",
                    "ما ستأخذه إلى جزيرة مهجورة",
                    "شيء جربته مؤخرًا",
                    "المشروبات المفضلة",
                    "مكافآت تمنحها لنفسك",
                    "برامج وأنمي من الماضي",
                    "روائح وأصوات مفضلة",
                    "العصر الذي ستزوره بآلة الزمن",
                    "الرياضات المفضلة",
                    "فيديوهات وبثوث تشاهدها كثيرًا",
                    "ذكريات غداء المدرسة",
                    "خطأ وقعت فيه مؤخرًا",
                    "متاجر ومطاعم موصى بها",
                    "ألوان وأزياء مفضلة",
                    "كنوزك وأغراضك العزيزة",
                    "لو استطعت فعل أي شيء ليوم واحد",
                ),
            ),
            (
                "hi".to_string(),
                (
                    "पसंदीदा खाना",
                    "आजकल आप किसमें डूबे हैं",
                    "यात्रा की यादें",
                    "बचपन के सपने",
                    "सुझावित फ़िल्में और शो",
                    "छुट्टी कैसे बिताते हैं",
                    "हाल की सबसे अच्छी खरीदारी",
                    "पसंदीदा संगीत",
                    "अपने गृहनगर की शान",
                    "इस हफ़्ते की छोटी-सी ख़ुशी",
                    "अगर लॉटरी लग जाए तो",
                    "पसंदीदा गेम",
                    "हाल की सुर्खियाँ जो ध्यान खींच गईं",
                    "आपकी खास डिश / पसंदीदा खाना",
                    "जिस सेलिब्रिटी से मिलना चाहेंगे",
                    "इस साल के लक्ष्य",
                    "पसंदीदा मौसम और उसकी वजह",
                    "बचपन के पुराने खेल",
                    "हाल में हँसी दिलाने वाली बात",
                    "सुझावित किताबें और मांगा",
                    "पसंदीदा जानवर / पालतू की कहानियाँ",
                    "जगहें जहाँ जाना चाहेंगे",
                    "स्कूल के दिनों की यादें",
                    "हाल में देखा सपना",
                    "पसंदीदा एनीमे",
                    "वीरान द्वीप पर क्या ले जाएँगे",
                    "हाल में आज़माई नई चीज़",
                    "पसंदीदा पेय",
                    "खुद को दिया गया इनाम",
                    "पुराने टीवी शो और एनीमे",
                    "पसंदीदा खुशबू और आवाज़ें",
                    "टाइम मशीन से किस युग में जाएँगे",
                    "पसंदीदा खेल",
                    "अक्सर देखे जाने वाले वीडियो और स्ट्रीम",
                    "स्कूल के लंच की यादें",
                    "हाल की कोई गड़बड़",
                    "सुझावित दुकानें और रेस्तराँ",
                    "पसंदीदा रंग और फ़ैशन",
                    "ख़ज़ाना और प्रिय चीज़ें",
                    "अगर एक दिन कुछ भी कर सकें तो",
                ),
            ),
        ]);
        let mut JST = datetime.timezone(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0));
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
