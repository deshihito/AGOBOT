//! 「うそ答えクイズ」（Fibbage 系）の純ロジックと問題バンク。
//!
//! - お題（本当の答えのあるトリビア）に各自が嘘の答えを書く。
//! - 本物＋全員の嘘をシャッフルして提示し、全員が「本物だと思うもの」に投票。
//! - 得点: 本物を選ぶと +2点、自分の嘘が1人に選ばれるごとに +1点。
//! - 嘘が本物と一致した場合は提出を認めない（書き直し扱い）。
//!
//! 問題・答えは一般知識ベースの自作バンク。

use std::collections::HashMap;

use serde_json::Value;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// import random (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/liequiz/liequiz.py:12:0)

pub const QUESTIONS: &[(&str, &str)] = &[("日本で一番高い山は富士山ですが、二番目に高い山は？", "北岳"), ("パンダの主食として有名な植物は？", "竹"), ("東京スカイツリーの高さは何メートル？", "634"), ("人間の体で一番大きな臓器は？", "皮膚"), ("寿司のシャリを漢字で書くと？", "舎利"), ("将棋の駒で、成ると「と」になる駒は？", "歩"), ("日本最古の貨幣とされる硬貨の名前は？", "和同開珎"), ("月までの距離はおよそ何万キロメートル？", "38万キロ"), ("カレーの辛さを示す単位として知られるのは？", "スコヴィル"), ("世界で一番大きな砂漠は？", "南極大陸"), ("ピアノの鍵盤は全部で何鍵？", "88"), ("トランプのジョーカーを除いた枚数は？", "52"), ("日本の都道府県で一番面積が小さいのは？", "香川県"), ("金魚の祖先とされる魚は？", "フナ"), ("富士山が最後に噴火したのは何年？", "1707年"), ("英語で「ありがとう」を表す“thank”の語源となった言葉の意味は？", "考える"), ("蜂が一度に運べる花の蜜は、体の重さのおよそ何倍まで？", "半分ほど"), ("オリンピックの五輪の色に含まれない色は？", "紫"), ("日本で初めて地下鉄が開通した都市は？", "東京"), ("サッカーボールの面の数は全部でいくつ？", "32"), ("人間の味覚で、舌の先端が特に感じやすいとされた味は？", "甘味"), ("カタツムリの歯はおよそ何本あると言われる？", "1万本以上"), ("世界一深い湖の名前は？", "バイカル湖"), ("漢字の「鬱」は全部で何画？", "29画"), ("日本最長の川は？", "信濃川"), ("飛行機のブラックボックスの実際の色は？", "オレンジ色"), ("チョコレートの原料であるカカオの原産地は？", "中南米"), ("月に初めて降り立った宇宙飛行士は？", "ニール・アームストロング"), ("パリのエッフェル塔は夏と冬で高さが変わる。その差はおよそ何センチ？", "15センチ"), ("タコの心臓はいくつある？", "3つ"), ("世界で一番売れた小説シリーズとされるのは？", "ハリー・ポッター"), ("寿司ネタの「玉子」は何の卵？", "鶏の卵"), ("日本の硬貨で、真ん中に穴が開いているのは五円玉と何円玉？", "五十円玉"), ("バイオリンの弦は全部で何本？", "4本"), ("太陽の表面温度はおよそ何度？", "6000度"), ("カメレオンが色を変える主な理由は？", "体温調節と感情表現"), ("世界一小さい鳥の名前は？", "マメハチドリ"), ("囲碁の碁盤は縦横何路？", "19路"), ("日本で一番古い木造建築とされる建物は？", "法隆寺の五重塔"), ("マグロの英語名は？", "ツナ"), ("人間の指紋は一人ひとり違うが、同じだとされる動物の鼻の紋がある。その動物は？", "犬"), ("富士山の山頂にある施設は郵便局と何？", "神社"), ("世界の海で一番面積が大きいのは？", "太平洋"), ("アルファベットで一番使用頻度が高い文字は？", "E"), ("将棋で最初に動かせる駒の手数は何通り？", "30通り"), ("日本の国歌「君が代」の歌詞が載っている最古の歌集は？", "古今和歌集"), ("カレーライスが日本に伝わったのはどこの国の料理経由？", "イギリス"), ("ペンギンが住んでいない大陸は？", "北アメリカ大陸"), ("エレベーターが落ちたとき一番安全とされる姿勢は？", "床に寝そべる"), ("世界一長い万里の長城の長さはおよそ何キロ？", "2万キロ以上"), ("日本で一番降水量が多いとされる地域の県は？", "屋久島のある鹿児島県"), ("ハチミツが腐りにくい主な理由は？", "水分が少なく糖度が高いから"), ("オリンピックのマラソンの距離はおよそ何キロ？", "42キロ"), ("トランプのキングに髭がないのは何のキング？", "ハートのキング"), ("月は地球から毎年およそ何センチ離れている？", "3.8センチ"), ("日本最古の温泉とされる3つの温泉「日本三古湯」の一つ、兵庫県にある温泉は？", "有馬温泉"), ("サメの骨はほとんど何でできている？", "軟骨"), ("世界一高いビル「ブルジュ・ハリファ」の高さはおよそ何メートル？", "828メートル"), ("カレーの「ナン」は何語で「パン」という意味？", "ペルシア語"), ("人間の体で一番硬い部分は？", "歯のエナメル質"), ("日本の信号機の「進め」の色は緑ではなく何色と法律で定められている？", "青色"), ("コアラが起きている時間は1日およそ何時間？", "4時間ほど"), ("最初のビデオゲームとされる「スペースウォー!」が作られたのは何年？", "1962年"), ("富士山の高さ3,776メートルは、覚え方で「ミナナロウ」と読むが、実際の標高に最も近い言い換えは？", "3,775.51メートル")];

pub const ROUNDS_DEFAULT: i64 = 5;

pub const POINTS_TRUTH: i64 = 2;

pub const POINTS_FOOL: i64 = 1;

pub fn normalize(text: String) -> String {
    unicodedata
        .normalize(
            "NFKC",
            format!("{}", {
                let __v = (text).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    ""
                }
            }),
        )
        .replace(" ", "")
        .replace("　", "")
        .strip()
        .lower()
}

pub struct LieQuizSession {
    pub players: Option<Value>,
    pub questions: Option<Value>,
    pub rng: Option<Value>,
    pub round_index: i64,
    pub scores: HashMap<i64, i64>,
    pub lies: HashMap<i64, String>,
    pub choices: Vec<Value>,
    pub votes: HashMap<i64, i64>,
}
impl LieQuizSession {
    pub fn new(players: Vec<i64>, questions: Vec<(String, String)>, rng: Value) -> Self {
        let mut __this = Self {
            players: None,
            questions: None,
            rng: None,
            round_index: 0i64,
            scores: std::collections::HashMap::new(),
            lies: std::collections::HashMap::new(),
            choices: Vec::new(),
            votes: std::collections::HashMap::new(),
        };
        if ((players).len() as i64) < 3 {
            __xlate_raise("ValueError", format!("{}", "3人以上必要です"));
        }
        __this.players = Some(serde_json::json!(players
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.questions = Some(serde_json::json!(questions
            .iter()
            .cloned()
            .collect::<Vec<_>>()));
        __this.rng = Some(serde_json::json!(__truthy(&rng) || random.Random()));
        __this.round_index = -1;
        __this.scores = players
            .iter()
            .map(|uid| (*uid, 0))
            .collect::<std::collections::HashMap<_, _>>();
        __this.lies = HashMap::new();
        __this.choices = vec![];
        __this.votes = HashMap::new();
        __this
    }
    pub fn current_q(&mut self) -> (String, String) {
        self.questions[self.round_index as usize]
    }
    pub fn finished(&mut self) -> bool {
        self.round_index >= ((self.questions).len() as i64)
    }
    pub fn next_round(&mut self) -> Option<String> {
        self.round_index += 1;
        self.lies = HashMap::new();
        self.choices = vec![];
        self.votes = HashMap::new();
        if self.finished() {
            return None;
        }
        Some(self.current_q()[0 as usize])
    }
    pub fn submit_lie(&mut self, user_id: i64, text: String) -> String {
        if self.finished() || !self.players.contains(&user_id) {
            return "invalid".to_string();
        }
        text = format!("{}", {
            let __v = (text).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        })
        .trim()
        .to_string();
        if !(!(text).is_empty()) || self.lies.contains_key(&user_id) {
            return "invalid".to_string();
        }
        if normalize(text) == normalize(self.current_q()[1 as usize]) {
            return "is_truth".to_string();
        }
        if self
            .lies
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .any(|t| normalize(*t) == normalize(text))
        {
            return "duplicate".to_string();
        }
        self.lies.insert(user_id, text);
        "ok".to_string()
    }
    pub fn build_choices(&mut self) {
        todo!("UNIMPLEMENTED: method `build_choices` return type annotation has no Rust equivalent")
    }
    pub fn vote(&mut self, user_id: i64, choice_index: i64) -> bool {
        if !self.players.contains(&user_id) || self.votes.contains_key(&user_id) {
            return false;
        }
        if !({
            let __cmp_0 = choice_index;
            (0 <= __cmp_0) && (__cmp_0 < ((self.choices).len() as i64))
        }) {
            return false;
        }
        if __xlate_index(&self.choices, choice_index as i64)
            .get("author")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "author")))
            .clone()
            == user_id
        {
            return false;
        }
        self.votes.insert(user_id, choice_index);
        true
    }
    pub fn tally(&mut self) {
        todo!("UNIMPLEMENTED: method `tally` return type annotation has no Rust equivalent")
    }
    pub fn standings(&mut self) -> Vec<(i64, i64)> {
        {
            let mut __v = self
                .scores
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .clone();
            let __kf = |kv| (-kv[1 as usize], kv[0 as usize]);
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        }
    }
    pub fn winners(&mut self) -> Vec<i64> {
        let mut rows = self.standings();
        if !(!(rows).is_empty()) {
            return vec![];
        }
        let mut best = (__xlate_index(&rows, 0 as i64)).1;
        rows.iter()
            .filter_map(|__comp_item| {
                let (uid, s) = __comp_item.clone();
                if s == best {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
