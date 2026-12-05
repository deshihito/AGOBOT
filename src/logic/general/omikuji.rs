//! おみくじの運勢データと抽選ロジック（Discord 非依存の純粋部分）。
//! 元: core/general/omikuji/fortunes.py
//!     core/general/omikuji/cog.py（抽選まわりの定数とクールダウン）
//!     core/general/omikuji/store.py（回数制限の対象外ユーザー判定のみ）
//!
//! 運勢は実物の定番12段階（浅草寺式の降順）。重みは合計100に固定。
//! 札には4種のフォーマット（通常/豪華/辛口/ゲーミング）があり、引く
//! たびにまずフォーマットを抽選し、そのフォーマット専用の重みで
//! 運勢を引く。フォーマットは完全に運で決まる。
//!
//! 抽選はシード付き RNG で行い、同じ (ギルド, ユーザー, JST日付) では
//! 必ず同じ結果になる。決定的 RNG は CPython `random.Random` の
//! 文字列シード手順（SHA-512 経由の初期化＋MT19937＋getrandbits 棄却
//! サンプリング）をそのまま再現しており、Python 版と抽選結果が
//! 完全一致する（テストで実物の Python 出力と突き合わせ済み）。
//! 画像描画（render.py）と保存ストア（store.py の JSON 入出力）は対象外。

use std::collections::HashMap;

/// 運勢ランク（良い順、Python 版 `RANKS`）。
pub const RANKS: [&str; 12] = [
    "大吉",
    "中吉",
    "小吉",
    "吉",
    "半吉",
    "末吉",
    "末小吉",
    "凶",
    "小凶",
    "半凶",
    "末凶",
    "大凶",
];

/// ランクの重み（合計100、通常フォーマットのテーブル）。
pub const RANK_WEIGHTS: [u32; 12] = [12, 18, 16, 20, 6, 9, 3, 8, 3, 2, 2, 1];

/// 札のフォーマット（ユーザーは選べない。引くたびに抽選で決まる）。
pub const FORMATS: [&str; 4] = ["normal", "luxury", "spicy", "gaming"];

/// フォーマット自体の抽選の重み（合計100、FORMATS と同順）。
/// gaming は別レア枠として 5 に絞る。
pub const FORMAT_WEIGHTS: [u32; 4] = [55, 15, 25, 5];

/// フォーマット別のランク重み（FORMATS と同順、いずれも合計100、RANKS と同順）。
/// luxury は下位3ランク（半凶・末凶・大凶）が重み0＝絶対に出ない。
/// gaming は末凶だけ重み0。
pub const FORMAT_RANK_WEIGHTS: [[u32; 12]; 4] = [
    RANK_WEIGHTS,
    [22, 22, 18, 22, 5, 6, 2, 2, 1, 0, 0, 0],
    [4, 8, 10, 16, 8, 12, 6, 16, 7, 5, 4, 4],
    [18, 20, 16, 22, 6, 8, 3, 4, 1, 1, 0, 1],
];

/// フォーマットのランク重みを引く（未知のフォーマットは通常テーブル）。
pub fn rank_weights_for_format(fmt: &str) -> &'static [u32; 12] {
    match FORMATS.iter().position(|&f| f == fmt) {
        Some(i) => &FORMAT_RANK_WEIGHTS[i],
        None => &RANK_WEIGHTS,
    }
}

/// 項目別運勢の項目（実物の定番10項目、表示順）。
pub const ITEMS: [&str; 10] = [
    "願望", "待人", "失物", "旅行", "商売", "学問", "恋愛", "病気", "転居", "縁談",
];

/// 和歌プール（RANKS と同順、各ランク3首 × (上の句, 下の句)）。
pub const WAKA: [[(&str, &str); 3]; 12] = [
    [
        ("春の野に 若菜つむ袖 露ながら", "仰ぐ空には 日の出づる見ゆ"),
        ("雲晴れて 峰に光の さしにけり", "行く手に花の 香ぞ匂ひける"),
        ("舟出する 沖の白波 静かにて", "追ひ風受けて 港を離る"),
    ],
    [
        ("山深く 分け入る道の 細けれど", "越えれば里の 灯ぞ見えける"),
        ("雨のちの 虹のかかれる 空見れば", "心も晴れて 歩み軽やか"),
        (
            "種まきし 田に雨降りて 実のる秋",
            "待つ身に嬉し 豊作の知らせ",
        ),
    ],
    [
        ("軒端なる 梅一輪の ほころびて", "小さき幸の 春を知らせる"),
        (
            "せせらぎに 魚の跳ねける 朝まだき",
            "ささやかなれど 喜びぞある",
        ),
        (
            "庭の隅 千草の花の 咲きそめて",
            "踏まれずにいる 強さを持てり",
        ),
    ],
    [
        ("東風吹きて 柳の糸の なびくころ", "物事すべて 順に流れる"),
        ("月澄みて 影も清らの 夜半かな", "迷ひなければ 道は開ける"),
        ("耕せる 田畑に恵み 雨降りて", "実りの秋は 近づきにけり"),
    ],
    [
        ("半ば開く 蕾は色の 定まらず", "焦らず待てば やがては咲かむ"),
        ("山路にて 霧の晴れ間の 見ゆる時", "足元照らす 日影ぞ嬉し"),
        (
            "川の瀬に 半ば渡りて 立ち止まる",
            "流れ見極め 進めば良からむ",
        ),
    ],
    [
        ("冬の間 雪の下なる 芽吹き草", "春の来るをば 黙して待てり"),
        ("長き夜の 果てに東の 白む見ゆ", "苦労の末に 光ぞ差す"),
        ("遅咲きの 桜は花の 盛りをば", "人の知らぬ間 静かに誇る"),
    ],
    [
        ("野辺の隅 小さき花の ひっそりと", "咲くを見つけて 心安らぐ"),
        ("暮れ方の 空に一番 星瞬く", "大きからねど 確かな光"),
        (
            "浅き瀬に 小魚群れて 遊ぶ見ゆ",
            "ささやかな幸 日々にありけり",
        ),
    ],
    [
        ("夕立に 濡れる旅路の 険しくて", "宿を求めて 歩みを止める"),
        (
            "風強く 木の葉散りゆく 庭の隅",
            "落ち着く先の また見え分かず",
        ),
        ("霧深く 行く先見えぬ 山路かな", "無理に進まず 足を止めよ"),
    ],
    [
        ("小雨降る 傘も無き身の 帰り道", "濡れつつも行く 家は近けれ"),
        (
            "石につまづき 転びかけてぞ 立ち直る",
            "小さき難は 戒めと知れ",
        ),
        ("曇り空 鳥の声さへ 遠ざかり", "胸騒ぎする 日和なりけり"),
    ],
    [
        ("嵐吹く 海は荒れて 舟出せず", "港に留まり 時を待つべし"),
        ("稲妻の 光に驚く 夜半かな", "半ば憂ひの 影ぞ差しける"),
        (
            "実らざる 木の枝折れて 落ちにけり",
            "根は確かなれど 花は遠かり",
        ),
    ],
    [
        ("日暮れて なお遠くある 宿の灯", "足は重くて 進みかねつつ"),
        ("枯れ枝に 烏の鳴くは 夕間暮れ", "末の頼みも 薄くなりゆく"),
        ("底冷えの 夜半に夢の 覚め果てて", "明けぬ夜長く 暁は遠し"),
    ],
    [
        ("闇深く 星の影さへ 見えぬ夜に", "ただ静まりて 時を待つべし"),
        (
            "吹雪く野に 道も絶え果て 立ち尽くす",
            "春の便りの 来るを待つ身に",
        ),
        ("底なしの 淵を覗けば 身の震ふ", "退くも勇気 進むなかれ"),
    ],
];

/// 総合の短文プール（RANKS と同順、各ランク3文）。
pub const SUMMARIES: [[&str; 3]; 12] = [
    [
        "何事も心のままに運ぶ時運の盛り。ただし驕れば運は逃げるゆえ、謙虚さを忘れるな。",
        "長年の願いも叶う絶好の運気。人への感謝を忘れず、思い切って進むが良い。",
        "運気は頂点にある。新しい事に挑む好機なれど、足元を固める慎重さも持て。",
    ],
    [
        "物事は順調に整いゆく運気。あと一押しの努力が実を結ぶであろう。",
        "望みは高く持って良い時運。ただし油断すれば小吉にも劣る、気を引き締めよ。",
        "周囲の助けも得られる良い運気。焦らず着実に進めば望み叶う。",
    ],
    [
        "大きな実りではないが、確かな幸が積み重なる運気。日々の小さな喜びを大切に。",
        "運気は上向き。欲張らず、今あるものを守り育てれば次第に開ける。",
        "ささやかな願いが叶う時運。感謝の心が更なる幸を呼ぶであろう。",
    ],
    [
        "運気は平穏にして良好。普段通りの努力が実を結ぶ穏やかな時運である。",
        "物事は滞りなく運ぶであろう。新しい事も試みて良い時期。",
        "心安らかに過ごせる運気。周囲との和を大切にすれば更に良くなる。",
    ],
    [
        "運気は半ば開きつつある。焦って動けば損をし、落ち着いて進めば実る。",
        "良い芽はあるが、まだ形にならぬ時運。準備を怠らなければ吉に転じる。",
        "望みの半ばは叶う運気。残りは自らの努力と忍耐次第である。",
    ],
    [
        "初めは思い通りに運ばないが、終わりには良い結果が待つ運気。諦めるな。",
        "苦労は多いが、末に報われる時運。辛抱強く進めば道は開ける。",
        "今は実らなくとも、やがて実る兆しあり。種を蒔き続けることが大切。",
    ],
    [
        "末に小さな幸が訪れる運気。大きな期待はせず、身近な喜びを見つけよ。",
        "運気は控えめながら上向き。無理をしなければ小さな望みは叶うであろう。",
        "目立つ幸ではないが、穏やかな日々が待つ時運。足るを知るが吉。",
    ],
    [
        "運気は低く、物事は滞りがち。無理に動かず、静かに時を待つが賢明。",
        "思わぬ障りが出やすい時運。大事な決断は先に延ばし、身の回りを整えよ。",
        "今は忍耐の時期。焦れば傷は深くなる。慎重に日々を過ごすべし。",
    ],
    [
        "小さな災いが降りかかりやすい運気。油断をしなければ大事には至らない。",
        "運気はやや下り坂。確認を怠ると小さな綻びが広がるゆえ注意せよ。",
        "些細な行き違いに気を付けよ。冷静に対処すれば難は小さく済む。",
    ],
    [
        "運気は半ば塞がり、思うように進まぬ時運。計画の見直しが必要である。",
        "良い兆しと悪い兆しが交錯する。欲を出せば凶に傾くゆえ控えめに。",
        "障りが多く、心労の絶えぬ時期。助けを求める勇気も必要である。",
    ],
    [
        "運気は低く、好転の兆しは遠い。末に至るまで用心を怠るな。",
        "初め良く見えても油断は禁物。終わりに難が待ち受けやすい時運。",
        "今は雌伏の時。無理な挑戦は避け、来るべき時に備えて力を蓄えよ。",
    ],
    [
        "運気は最も低く、何事も思うに任せぬ時運。動かず、静かに嵐の過ぎるを待て。",
        "災いが重なりやすい時期。大事な事は全て先延ばしにし、身を守るを第一とせよ。",
        "今は耐えるほか無い運気。しかしいつまでも続く冬は無い。希望を捨てるな。",
    ],
];

/// 項目別運勢プール（RANKS × ITEMS と同順、各項目3文）。
pub const ITEM_FORTUNES: [[[&str; 3]; 10]; 12] = [
    [
        [
            "思いのままに叶う",
            "長年の望みも叶う時",
            "願えば叶う絶好の運気",
        ],
        [
            "来る。嬉しい知らせを携えて",
            "来る。遅れることなし",
            "来る。思いがけぬ再会あり",
        ],
        [
            "出る。手近な所にあり",
            "出る。探すまでもなく見つかる",
            "出る。人の手を借りて戻る",
        ],
        [
            "大いに良し。何処へでも",
            "良し。思わぬ幸に恵まれる",
            "良し。連れとの旅が吉",
        ],
        [
            "大いに利あり。攻めるべし",
            "利益大。信用が実を結ぶ",
            "繁盛する。新しい取引も吉",
        ],
        [
            "努力は必ず実る。安心して励め",
            "大いに進む。目標を高く持て",
            "実力以上が出せる運気",
        ],
        [
            "思いは実る。勇気を出せ",
            "良縁あり。進展は早い",
            "心は通じ合う。迷うな",
        ],
        [
            "速やかに治る。心配なし",
            "回復に向かう。養生が効く",
            "軽く済む。安心して良い",
        ],
        [
            "大いに良し。急いでも良い",
            "良し。良い住まいが見つかる",
            "良し。新生活は順調",
        ],
        [
            "整う。良縁に恵まれる",
            "まとまる。周囲も喜ぶ縁",
            "進めて良し。吉日を選べ",
        ],
    ],
    [
        [
            "叶う。焦らなければ確実",
            "叶う兆し十分にあり",
            "努力次第で大きく叶う",
        ],
        [
            "来る。少し遅れるであろう",
            "来る。音信が先に届く",
            "来る。夕方以降が濃厚",
        ],
        [
            "出る。探し方を変えれば見つかる",
            "出る。身近な人の近くにあり",
            "出る。諦めかけた頃に",
        ],
        [
            "良し。計画通りに進め",
            "良し。道中の小難はあれど無事",
            "良し。西の方角が特に吉",
        ],
        [
            "利あり。着実に伸びる",
            "利益は確実。焦るな",
            "良い取引に恵まれる",
        ],
        [
            "励めば実る。手を抜くな",
            "進歩あり。復習が実を結ぶ",
            "集中すれば成果は大きい",
        ],
        [
            "進展あり。一歩踏み出せ",
            "良い兆し。素直になれば実る",
            "縁は深まる。焦らずに",
        ],
        [
            "治る。少し時を要する",
            "回復は順調。無理はするな",
            "養生すれば確実に良くなる",
        ],
        [
            "良し。じっくり選べば吉",
            "良し。急がなければ良い物件あり",
            "進めて良い。東が吉",
        ],
        [
            "まとまる方向。話を進めよ",
            "良縁。周囲の後押しあり",
            "整いゆく。焦らずとも良い",
        ],
    ],
    [
        [
            "小さな望みから叶い始める",
            "叶うが欲張れば逃げる",
            "時を待てば少しずつ叶う",
        ],
        [
            "来る。気長に待てば来る",
            "来る。予定より遅れるであろう",
            "音信あり。来訪はその後",
        ],
        [
            "出る。意外な場所から",
            "出る。家族に尋ねてみよ",
            "出る。高い所を探せ",
        ],
        [
            "良し。近場が特に吉",
            "小旅行が吉。大事には至らず",
            "良し。土産運あり",
        ],
        [
            "小さい利が積み重なる",
            "利は薄いが確実にある",
            "焦らなければ損はなし",
        ],
        [
            "少しずつ進む。継続が力",
            "小さな成果が積み上がる",
            "基礎を固めれば伸びる",
        ],
        [
            "小さな進展あり。焦るな",
            "縁は細くとも繋がっている",
            "優しさが実を結ぶ兆し",
        ],
        [
            "治る。長引かぬよう養生せよ",
            "回復に向かう。小さな不調のみ",
            "心配は少ない。休息が薬",
        ],
        [
            "良し。ただし急ぐな",
            "小規模な移転が吉",
            "良し。身近な場所に良縁",
        ],
        [
            "少しずつ整う。急ぐな",
            "まとまる兆しあり。待て",
            "良縁は近い。見逃すな",
        ],
    ],
    [
        [
            "叶う。普段の行いが実る",
            "叶う方向。誠実に進め",
            "望みは届く。焦らずに",
        ],
        [
            "来る。約束通りに",
            "来る。昼頃が目安",
            "来る。手土産を持って",
        ],
        [
            "出る。置いた場所を思い出せ",
            "出る。引き出しの中を探せ",
            "出る。諦めず探せば見つかる",
        ],
        [
            "良し。無事に往き帰る",
            "良し。同行者と和せよ",
            "良し。北の方角が吉",
        ],
        [
            "利あり。誠実な商いが実る",
            "順調。いつも通りに進め",
            "利益は標準。安定する",
        ],
        [
            "励めば伸びる。油断するな",
            "成果は出る。復習を怠るな",
            "着実に進む。焦る必要なし",
        ],
        [
            "穏やかに進展する",
            "縁は続く。誠実さが鍵",
            "良い関係が築ける時期",
        ],
        [
            "治る。医師の言う通りに",
            "回復する。焦らず養生せよ",
            "軽快に向かう。心配するな",
        ],
        [
            "良し。時期を選べば吉",
            "進めて良い。南が吉",
            "良し。家族の同意が鍵",
        ],
        [
            "整う。順調に進むであろう",
            "まとまる。良い縁である",
            "話は進む。誠意を見せよ",
        ],
    ],
    [
        [
            "半ば叶う。残りは努力次第",
            "叶いかけるが油断すれば逸れる",
            "焦れば遠のく。落ち着けば叶う",
        ],
        [
            "来るか来ないか半々。音信はある",
            "来るが大いに遅れる",
            "半ば諦めかけた頃に来る",
        ],
        [
            "出るか出ないか際どい所",
            "出る可能性は半ば。人に聞け",
            "手間はかかるが出る兆しあり",
        ],
        [
            "行くなら慎重に。計画を練れ",
            "近場なら良し。遠方は控えめに",
            "連れ次第。準備が運を分ける",
        ],
        [
            "利は半ば。欲を出せば損する",
            "持ち直す兆し。焦るな",
            "良い話と悪い話が半々に見極めよ",
        ],
        [
            "怠れば落ち、励めば伸びる境目",
            "半分は届いている。詰めが甘い",
            "努力の方向を正せば実る",
        ],
        [
            "気持ちは半ば通じている",
            "進むも退くも自分次第",
            "縁はあるが育てる努力が要る",
        ],
        [
            "治るが長引く恐れ。養生せよ",
            "良くなりかけて油断すると戻る",
            "半ば回復。無理は禁物",
        ],
        [
            "急ぐな。半ば整ってから動け",
            "良い話は半々。条件を確かめよ",
            "時期尚早。下調べを重ねよ",
        ],
        [
            "半ば整う。あと一押しが要る",
            "話は出るが決め手に欠ける",
            "相手の気持ちを確かめてから",
        ],
    ],
    [
        [
            "今は叶わずとも末に叶う",
            "遅れて叶う。諦めるな",
            "初めは難しく末に望みあり",
        ],
        [
            "遅れて来る。気長に待て",
            "来るが季節が変わる頃",
            "音信が遅いが来訪はある",
        ],
        [
            "すぐには出ないが末に見つかる",
            "出る。忘れた頃にひょっこりと",
            "出る。人の手に渡って戻る",
        ],
        [
            "初めの障りはあれど末は順調",
            "出発を遅らせれば吉",
            "帰り道に幸あり。計画は慎重に",
        ],
        [
            "初めは苦しく末に利が出る",
            "今は種まき。収穫は後になる",
            "焦れば損。末に持ち直す",
        ],
        [
            "今は伸び悩むが末に開ける",
            "苦労の末に理解が深まる",
            "諦めず続ければ末に実る",
        ],
        [
            "今は実らずとも末に縁が結ばれる",
            "遅れて進展する。焦るな",
            "すれ違いの末に心が通じる",
        ],
        [
            "長引くが末には回復する",
            "今は辛いが次第に軽くなる",
            "完治は先だが希望はある",
        ],
        [
            "急げば損。末の時期が吉",
            "今は動くな。機を待てば好機あり",
            "遅らせるほど良い物件に当たる",
        ],
        [
            "今は整わずとも末にまとまる",
            "遅れて良縁が訪れる",
            "焦れば壊れる。時を待てば整う",
        ],
    ],
    [
        [
            "末に小さく叶う。多くは望むな",
            "大きな望みは遠いが小望みは叶う",
            "今は叶わず。末に兆しあり",
        ],
        [
            "来るが大いに遅れるであろう",
            "音信のみ先に。来訪は末になる",
            "来る可能性は薄いが零ではない",
        ],
        [
            "出にくい。出れば僥倖と思え",
            "末に見つかるかも知れない",
            "探す手間ほどの価値は薄い",
        ],
        [
            "末に小さな楽しみ。無理は避けよ",
            "近場で十分。遠出は控えめに",
            "帰路に小さな幸あり",
        ],
        [
            "利は薄い。末に少し戻る",
            "大きな取引は避け小さく守れ",
            "損はせぬが儲けも少ない",
        ],
        [
            "末に少し伸びる。今は基礎を守れ",
            "成果は望めずとも前進はする",
            "怠れば落ちる。現状維持が目標",
        ],
        [
            "末に小さな進展があるやも知れぬ",
            "縁は細い。今は育てる時期",
            "期待し過ぎるな。自然に任せよ",
        ],
        [
            "回復は遅いが末に軽くなる",
            "長引く。焦らず養生に徹せよ",
            "大事には至らずとも油断するな",
        ],
        [
            "急ぐな。末の方が条件は良い",
            "今の場所でもう少し様子を見よ",
            "動くなら小規模に留めよ",
        ],
        [
            "末に話が出るかも知れない",
            "今は整わない。時を待て",
            "小さな縁から始まる兆し",
        ],
    ],
    [
        [
            "叶い難い。今は望みを変えよ",
            "叶わない。時を改めよ",
            "障害が多く望みは遠い",
        ],
        [
            "来ない。音信も途絶えがち",
            "来ない。他を当たれ",
            "待てど来ず。諦めが肝心",
        ],
        [
            "出ない。人の手に渡ったか",
            "出にくい。探すだけ無駄足",
            "出ない。新しく買い直せ",
        ],
        [
            "控えよ。道中に障りあり",
            "今は旅立つ時期ではない",
            "行けば災いが寄る。延期せよ",
        ],
        [
            "損が出る。手を広げるな",
            "利なし。新しい話には乗るな",
            "焦れば大損。守りに徹せよ",
        ],
        [
            "実らない。やり方を変えよ",
            "怠りが祟る。立て直しが必要",
            "集中できず落ちる。環境を整えよ",
        ],
        [
            "実らない。すれ違いが続く",
            "縁は薄い。今は引くが吉",
            "思いは届かない。時を改めよ",
        ],
        [
            "長引く。養生に専念せよ",
            "重くなる恐れ。早めに医師へ",
            "油断すれば悪化する。用心せよ",
        ],
        [
            "控えよ。今の場所に留まれ",
            "動けば損。時期を改めよ",
            "悪い話に乗りやすい。断れ",
        ],
        [
            "まとまらない。無理に進めるな",
            "破談の恐れ。今は話を出すな",
            "縁が遠い。時を待て",
        ],
    ],
    [
        [
            "叶いにくい。小さな望みに絞れ",
            "今は届かない。準備に徹せよ",
            "邪魔が入る。一旦引け",
        ],
        [
            "来る気配は薄い。音信を待て",
            "来ないか大いに遅れる",
            "期待外れに終わる恐れ",
        ],
        [
            "出にくい。隅々まで探し直せ",
            "出る可能性は低い",
            "出ても傷んでいるかも知れぬ",
        ],
        [
            "小さな障りあり。用心して行け",
            "予定の変更を覚悟せよ",
            "無理な日程は災いの元",
        ],
        [
            "小さい損が出る。見極めよ",
            "利は薄く障りあり。慎重に",
            "良い話ほど疑ってかかれ",
        ],
        [
            "伸び悩む。油断すると落ちる",
            "小さな躓きが響く。復習せよ",
            "集中が続かない。工夫が必要",
        ],
        [
            "小さな行き違いが起きやすい",
            "縁はあるが今は曇りがち",
            "言葉足らずが誤解を招く",
        ],
        [
            "長引き気味。無理をすれば悪化",
            "小さな不調が続く。休め",
            "回復は遅い。焦るな",
        ],
        [
            "小さい障りあり。急ぐな",
            "条件をよく確かめないと損する",
            "時期を少し遅らせよ",
        ],
        [
            "小さな障りで止まりやすい",
            "話は出ても進みにくい",
            "焦れば壊れる。様子を見よ",
        ],
    ],
    [
        [
            "半ば障りに遮られる。望みは遠い",
            "叶う見込み薄し。引き際を考えよ",
            "邪魔が多く今は進むな",
        ],
        [
            "来ない可能性が高い",
            "音信はあるが来訪は遠い",
            "半ば諦めるが賢明",
        ],
        [
            "出ない可能性が高い。諦めも必要",
            "人の手に渡り戻り難い",
            "出ても半ば傷んでいるであろう",
        ],
        [
            "障りが多い。延期が無難",
            "行くなら覚悟が要る。無理するな",
            "道中の難を覚悟せよ",
        ],
        [
            "損の方が多い。手を出すな",
            "半ば騙されやすい。契約は見直せ",
            "利は遠い。守りを固めよ",
        ],
        [
            "落ちる恐れが強い。猛省せよ",
            "努力が空回りする。助言を求めよ",
            "このままでは実らない",
        ],
        [
            "すれ違いが深まる。距離を置け",
            "縁は曇り切っている。今は退け",
            "思いが空回りする時期",
        ],
        [
            "悪化の恐れ。医師を変えるも手",
            "半ば重い。用心に用心を重ねよ",
            "回復は遠い。養生に専念せよ",
        ],
        [
            "動けば障りが多い。今は留まれ",
            "悪い条件に当たりやすい。断れ",
            "時期が悪い。先延ばしにせよ",
        ],
        [
            "半ば壊れかけている。無理は禁物",
            "まとまる見込みは薄い",
            "話が進んでも障りが出る",
        ],
    ],
    [
        [
            "初め良く見えても末に叶わない",
            "望みは末に遠のく。今は進むな",
            "叶う兆しは末に消える。用心せよ",
        ],
        [
            "末まで待てど来ない恐れ",
            "音信はあれど来訪は末に絶える",
            "来る話が流れる恐れあり",
        ],
        [
            "末まで出ない可能性が高い",
            "出る話が途中で消える。諦めよ",
            "見つかる見込みは末に絶たれる",
        ],
        [
            "帰路に障りあり。計画は見送れ",
            "末に難が待つ旅。今は行くな",
            "初め順調でも末に崩れる",
        ],
        [
            "初めの儲け話は末に損へ転ぶ",
            "末に資金が詰まる。用心せよ",
            "利は末に消える。契約を急ぐな",
        ],
        [
            "末に落ちる恐れ。気を抜くな",
            "詰めの甘さが末に祟る",
            "今のやり方では末に実らない",
        ],
        [
            "末にすれ違う。深追いはするな",
            "初めの熱は末に冷める恐れ",
            "縁は末に途切れやすい",
        ],
        [
            "末に重くなる恐れ。早めの対処を",
            "長引き末に悪化する兆し",
            "油断が末に祟る。養生せよ",
        ],
        [
            "末に障りが出る。今は動くな",
            "良い話が末に流れる恐れ",
            "移った先で難が出やすい",
        ],
        [
            "末に破談の恐れ。慎重に進めよ",
            "まとまりかけても末に崩れる",
            "話は末に流れる。時を改めよ",
        ],
    ],
    [
        [
            "叶わない。今は全てを止めよ",
            "望むだけ傷が深くなる。諦めよ",
            "望んでも障りばかり。時を待て",
        ],
        [
            "来ない。待ち続けるな",
            "音信絶え来訪なし",
            "来ない。期待を持つな",
        ],
        [
            "出ない。二度と戻らないと思え",
            "出ない。諦めて次へ進め",
            "人の手に渡り既に遠くにある",
        ],
        [
            "絶対に控えよ。災いが待つ",
            "行けば難に遭う。今は旅立つな",
            "全ての旅は見送るが身のため",
        ],
        [
            "大損の恐れ。一切の取引を止めよ",
            "手を出せば破綻しかねない",
            "誘いは全て罠と思え。断れ",
        ],
        [
            "全く実らない。休んで立て直せ",
            "落ちる。無理をすれば心身を壊す",
            "勉強どころではない。休息が先",
        ],
        [
            "縁は無い。一人で静かに過ごせ",
            "近づけば傷つく。離れるが良い",
            "思いは災いを呼ぶ。忘れる努力を",
        ],
        [
            "重くなる恐れ。直ちに医師の元へ",
            "命に関わる恐れ。用心せよ",
            "長く重い。周囲の助けを借りよ",
        ],
        [
            "絶対に動くな。今の場所が安全",
            "移れば災いが付いて来る",
            "話は全て断れ。時期が最悪",
        ],
        [
            "破談が身のため。今は話を出すな",
            "結べば不幸を招く縁。避けよ",
            "まとまる見込みなし。時を待て",
        ],
    ],
];

/// 1回のおみくじの結果（再描画しても同一になるよう値で保持する）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fortune {
    pub number: u32,
    pub rank: String,
    pub waka: (String, String),
    pub summary: String,
    pub items: Vec<(String, String)>,
    /// 札のフォーマット（FORMATS のいずれか。その日の結果に含めて固定する）。
    pub format: String,
}

/// 保存レコード相当のデータ（Python 版 `Fortune.to_dict` / `from_dict` の dict 形）。
/// JSON 入出力そのものは保存ストア側の責務とし、ここでは dict 形との
/// 相互変換だけを担う。`format` は導入前の旧レコードには無いため Option。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FortuneData {
    pub number: i64,
    pub rank: String,
    pub waka: Vec<String>,
    pub summary: String,
    pub items: Vec<Vec<String>>,
    pub format: Option<String>,
}

impl Fortune {
    /// Python 版 `to_dict` に対応する dict 形を返す。
    pub fn to_data(&self) -> FortuneData {
        FortuneData {
            number: self.number as i64,
            rank: self.rank.clone(),
            waka: vec![self.waka.0.clone(), self.waka.1.clone()],
            summary: self.summary.clone(),
            items: self
                .items
                .iter()
                .map(|(name, text)| vec![name.clone(), text.clone()])
                .collect(),
            format: Some(self.format.clone()),
        }
    }

    /// Python 版 `from_dict` に対応する復元。
    /// format が無い・空・未知の場合は「通常」に倒す（後方互換）。
    /// waka や items の要素数が不正な場合は None（Python 版では例外になり、
    /// 保存ストア側が「壊れている」として扱う）。
    pub fn from_data(raw: FortuneData) -> Option<Fortune> {
        let fmt = match raw.format.as_deref() {
            Some(f) if !f.is_empty() && FORMATS.contains(&f) => f.to_string(),
            _ => "normal".to_string(),
        };
        if raw.waka.len() != 2 {
            return None;
        }
        let mut items = Vec::with_capacity(raw.items.len());
        for pair in &raw.items {
            if pair.len() != 2 {
                return None;
            }
            items.push((pair[0].clone(), pair[1].clone()));
        }
        Some(Fortune {
            number: raw.number as u32,
            rank: raw.rank,
            waka: (raw.waka[0].clone(), raw.waka[1].clone()),
            summary: raw.summary,
            items,
            format: fmt,
        })
    }
}

/// おみくじ抽選が RNG に要求する操作（Python `random.Random` の該当メソッド）。
pub trait FortuneRng {
    /// `randint(a, b)`（両端含む）。
    fn randint(&mut self, a: i64, b: i64) -> i64;
    /// `randrange(n)`（0..n）。
    fn randrange(&mut self, n: usize) -> usize;
}

/// rand クレートの RNG はそのまま抽選に使える（分布は Python 版と同一。
/// 乱数列自体は一致しないため、決定的な再現が必要な場合は `CpythonRandom` を使う）。
impl<R: rand::Rng> FortuneRng for R {
    fn randint(&mut self, a: i64, b: i64) -> i64 {
        self.gen_range(a..=b)
    }

    fn randrange(&mut self, n: usize) -> usize {
        self.gen_range(0..n)
    }
}

/// 重み付きで1つ選ぶ（重み0の選択肢は絶対に選ばれない）。
fn weighted_pick<'a, R: FortuneRng>(rng: &mut R, options: &[&'a str], weights: &[u32]) -> &'a str {
    let total: i64 = weights.iter().map(|&w| w as i64).sum();
    let roll = rng.randint(1, total);
    let mut cumulative = 0i64;
    for (option, &weight) in options.iter().zip(weights.iter()) {
        cumulative += weight as i64;
        if roll <= cumulative {
            return option;
        }
    }
    options[options.len() - 1]
}

/// 札のフォーマットを抽選する（通常55 / 豪華15 / 辛口25 / ゲーミング5）。
pub fn pick_format<R: FortuneRng>(rng: &mut R) -> &'static str {
    weighted_pick(rng, &FORMATS, &FORMAT_WEIGHTS)
}

/// フォーマットの重みで運勢ランクを1つ選ぶ（既定は通常テーブル）。
pub fn pick_rank<R: FortuneRng>(rng: &mut R, fmt: &str) -> &'static str {
    weighted_pick(rng, &RANKS, rank_weights_for_format(fmt))
}

/// RNG から1回分のおみくじを引く（呼び出し順序は固定：決定的であること）。
/// 順序は フォーマット抽選 → そのフォーマットの重みで運勢抽選 →
/// 番号・和歌・総合・項目別 の順。
pub fn draw_fortune<R: FortuneRng>(rng: &mut R) -> Fortune {
    let fmt = pick_format(rng);
    let rank = pick_rank(rng, fmt);
    let number = rng.randint(1, 100) as u32;
    let rank_idx = RANKS.iter().position(|&r| r == rank).unwrap();
    let waka = WAKA[rank_idx][rng.randrange(WAKA[rank_idx].len())];
    let summary = SUMMARIES[rank_idx][rng.randrange(SUMMARIES[rank_idx].len())];
    let items = ITEMS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            (
                (*name).to_string(),
                ITEM_FORTUNES[rank_idx][i][rng.randrange(ITEM_FORTUNES[rank_idx][i].len())]
                    .to_string(),
            )
        })
        .collect();
    Fortune {
        number,
        rank: rank.to_string(),
        waka: (waka.0.to_string(), waka.1.to_string()),
        summary: summary.to_string(),
        items,
        format: fmt.to_string(),
    }
}

/// (ギルド, ユーザー, JST日付) から決定的な RNG を作る。
pub fn seeded_rng(guild_id: u64, user_id: u64, day: &str) -> CpythonRandom {
    CpythonRandom::from_str_seed(&format!("omikuji-v1:{guild_id}:{user_id}:{day}"))
}

// ---------------------------------------------------------------------------
// cog.py 由来: メッセージ発動の定数と再投稿クールダウン
// ---------------------------------------------------------------------------

/// メッセージ発動のトリガー語（cog.py `TRIGGER_PHRASE`）。
pub const TRIGGER_PHRASE: &str = "おみくじ";
/// 再表示のクールダウン秒数（cog.py `COOLDOWN_SECONDS`）。
pub const COOLDOWN_SECONDS: f64 = 30.0;

/// クールダウンの記録（cog.py の `_last_posted` と `_cooldown_left`）。
/// 時刻は呼び出し側の単調時計の値（秒）を渡す。
#[derive(Debug, Default)]
pub struct CooldownTracker {
    last_posted: HashMap<(u64, u64), f64>,
}

impl CooldownTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// 残りクールダウン秒数（未投稿なら 0.0、経過済みなら負になり得る。
    /// Python 版 `_cooldown_left` の戻り値そのまま）。
    pub fn cooldown_left(&self, guild_id: u64, user_id: u64, now: f64) -> f64 {
        match self.last_posted.get(&(guild_id, user_id)) {
            None => 0.0,
            Some(&last) => COOLDOWN_SECONDS - (now - last),
        }
    }

    /// 投稿したことを記録する。
    pub fn mark_posted(&mut self, guild_id: u64, user_id: u64, now: f64) {
        self.last_posted.insert((guild_id, user_id), now);
    }
}

// ---------------------------------------------------------------------------
// store.py 由来: 回数制限（1日1回）の対象外ユーザー
// ---------------------------------------------------------------------------

/// 回数制限の対象外ユーザー（ユーザー本人）。
/// このユーザーは毎回新規に抽選し、その日の固定結果には縛られない。
pub const UNLIMITED_USER_IDS: [u64; 1] = [1320705325686587408];

/// 回数制限の対象外ユーザーかどうか。
pub fn is_unlimited_user(user_id: u64) -> bool {
    UNLIMITED_USER_IDS.contains(&user_id)
}

// ---------------------------------------------------------------------------
// CPython `random.Random` の再現（文字列シード＋MT19937）
// ---------------------------------------------------------------------------

/// SHA-512（FIPS 180-4）。CPython の文字列シードが内部で使うため、
/// 依存追加を避けて最小実装を持つ（標準テストベクタで検証済み）。
fn sha512(data: &[u8]) -> [u8; 64] {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let bit_len = (data.len() as u128) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for block in msg.as_chunks::<128>().0 {
        let mut w = [0u64; 80];
        for i in 0..16 {
            w[i] = u64::from_be_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 64];
    for (i, v) in h.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// CPython `random.Random` の再現（MT19937）。
/// 整数シード・文字列シードの両方に対応し、`randint` / `randrange` の
/// 結果が実物の CPython と完全一致する。
pub struct CpythonRandom {
    mt: [u32; 624],
    index: usize,
}

impl CpythonRandom {
    /// 整数シード（CPython `random.Random(int)`）。
    /// キーは絶対値を32bitワード列（下位から）にしたもの。
    pub fn from_int_seed(seed: u64) -> Self {
        let mut key = Vec::new();
        let mut v = seed;
        loop {
            key.push((v & 0xFFFF_FFFF) as u32);
            v >>= 32;
            if v == 0 {
                break;
            }
        }
        Self::from_key(&key)
    }

    /// 文字列シード（CPython `random.Random(str)`、version=2 手順）。
    /// seed = int.from_bytes(utf8 + sha512(utf8).digest(), 'big') とし、
    /// その32bitワード列（下位から）をキーにする。
    pub fn from_str_seed(seed: &str) -> Self {
        let bytes = seed.as_bytes();
        let digest = sha512(bytes);
        let mut combined = bytes.to_vec();
        combined.extend_from_slice(&digest);
        // 先行ゼロバイトを落としてから、下位ワードからキー化する
        let start = combined
            .iter()
            .position(|&b| b != 0)
            .unwrap_or(combined.len());
        let significant = &combined[start..];
        let mut key = Vec::new();
        let mut end = significant.len();
        while end > 0 {
            let begin = end.saturating_sub(4);
            let mut word = 0u32;
            for &b in &significant[begin..end] {
                word = (word << 8) | b as u32;
            }
            key.push(word);
            end = begin;
        }
        if key.is_empty() {
            key.push(0);
        }
        Self::from_key(&key)
    }

    fn from_key(key: &[u32]) -> Self {
        let mut mt = [0u32; 624];
        // init_genrand(19650218)
        mt[0] = 19650218;
        for i in 1..624 {
            mt[i] = 1812433253u32
                .wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        // init_by_array(key)
        let mut i = 1usize;
        let mut j = 0usize;
        for _ in 0..624.max(key.len()) {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
        mt[0] = 0x8000_0000;
        Self { mt, index: 624 }
    }

    fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
            let mut xa = y >> 1;
            if y & 1 != 0 {
                xa ^= 0x9908_b0df;
            }
            self.mt[i] = self.mt[(i + 397) % 624] ^ xa;
        }
        self.index = 0;
    }

    /// CPython の getrandbits(k)（k<=32）。
    fn getrandbits(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        self.next_u32() >> (32 - k)
    }

    /// CPython の _randbelow(n)（getrandbits の棄却サンプリング）。
    fn randbelow(&mut self, n: u64) -> u64 {
        let k = 64 - n.leading_zeros(); // n.bit_length()（n>=1 前提）
        loop {
            let r = self.getrandbits(k) as u64;
            if r < n {
                return r;
            }
        }
    }
}

impl FortuneRng for CpythonRandom {
    fn randint(&mut self, a: i64, b: i64) -> i64 {
        a + self.randbelow((b - a + 1) as u64) as i64
    }

    fn randrange(&mut self, n: usize) -> usize {
        self.randbelow(n as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha512_standard_vectors() {
        assert_eq!(
            hex(&sha512(b"")),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
             47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
        assert_eq!(
            hex(&sha512(b"abc")),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn weights_all_sum_to_100() {
        assert_eq!(RANK_WEIGHTS.iter().sum::<u32>(), 100);
        assert_eq!(FORMAT_WEIGHTS.iter().sum::<u32>(), 100);
        for w in FORMAT_RANK_WEIGHTS {
            assert_eq!(w.iter().sum::<u32>(), 100);
        }
        // luxury は下位3ランク（半凶・末凶・大凶）が重み0
        let luxury = rank_weights_for_format("luxury");
        assert_eq!(luxury[9], 0);
        assert_eq!(luxury[10], 0);
        assert_eq!(luxury[11], 0);
        // gaming は末凶だけ重み0
        let gaming = rank_weights_for_format("gaming");
        assert_eq!(gaming[10], 0);
        assert!(gaming[11] > 0);
        // 未知のフォーマットは通常テーブル
        assert_eq!(rank_weights_for_format("bogus"), &RANK_WEIGHTS);
    }

    #[test]
    fn banks_shape() {
        assert_eq!(WAKA.len(), 12);
        assert_eq!(SUMMARIES.len(), 12);
        assert_eq!(ITEM_FORTUNES.len(), 12);
        for i in 0..12 {
            assert_eq!(WAKA[i].len(), 3);
            assert_eq!(SUMMARIES[i].len(), 3);
            assert_eq!(ITEM_FORTUNES[i].len(), 10);
        }
        assert_eq!(
            WAKA[0][0],
            ("春の野に 若菜つむ袖 露ながら", "仰ぐ空には 日の出づる見ゆ")
        );
        assert_eq!(ITEMS[0], "願望");
        assert_eq!(ITEMS[9], "縁談");
    }

    #[test]
    fn cpython_int_seed_sequences() {
        // 実物の CPython で確認した期待値:
        // random.Random(42) の randint(1,100) を8回
        let mut rng = CpythonRandom::from_int_seed(42);
        let got: Vec<i64> = (0..8).map(|_| rng.randint(1, 100)).collect();
        assert_eq!(got, vec![82, 15, 4, 95, 36, 32, 29, 18]);
        // random.Random(1234) の randrange(3) を10回
        let mut rng = CpythonRandom::from_int_seed(1234);
        let got: Vec<usize> = (0..10).map(|_| rng.randrange(3)).collect();
        assert_eq!(got, vec![1, 0, 0, 0, 2, 0, 2, 2, 0, 0]);
    }

    #[test]
    fn cpython_str_seed_pick_sequences() {
        // 実物の CPython: seeded_rng(555, 777, "2026-06-15") で pick_format を6回
        let mut rng = seeded_rng(555, 777, "2026-06-15");
        let fmts: Vec<&str> = (0..6).map(|_| pick_format(&mut rng)).collect();
        assert_eq!(
            fmts,
            vec!["normal", "gaming", "normal", "normal", "spicy", "normal"]
        );
        // 同じ RNG を続けて pick_rank("spicy") を6回（オラクル取得時の手順どおり）
        let ranks: Vec<&str> = (0..6).map(|_| pick_rank(&mut rng, "spicy")).collect();
        assert_eq!(ranks, vec!["吉", "末吉", "吉", "半凶", "半吉", "末吉"]);
    }

    #[test]
    fn cpython_seeded_draws_match_python() {
        // 実物の CPython (fortunes.draw_fortune(seeded_rng(...))) で確認した期待値
        {
            let got = draw_fortune(&mut seeded_rng(123, 456, "2026-01-01"));
            let expected = Fortune {
                number: 48,
                rank: "小凶".to_string(),
                waka: (
                    "曇り空 鳥の声さへ 遠ざかり".to_string(),
                    "胸騒ぎする 日和なりけり".to_string(),
                ),
                summary: "小さな災いが降りかかりやすい運気。油断をしなければ大事には至らない。"
                    .to_string(),
                items: vec![
                    ("願望".to_string(), "邪魔が入る。一旦引け".to_string()),
                    ("待人".to_string(), "来る気配は薄い。音信を待て".to_string()),
                    ("失物".to_string(), "出にくい。隅々まで探し直せ".to_string()),
                    ("旅行".to_string(), "無理な日程は災いの元".to_string()),
                    ("商売".to_string(), "利は薄く障りあり。慎重に".to_string()),
                    ("学問".to_string(), "小さな躓きが響く。復習せよ".to_string()),
                    ("恋愛".to_string(), "言葉足らずが誤解を招く".to_string()),
                    ("病気".to_string(), "小さな不調が続く。休め".to_string()),
                    ("転居".to_string(), "時期を少し遅らせよ".to_string()),
                    ("縁談".to_string(), "話は出ても進みにくい".to_string()),
                ],
                format: "luxury".to_string(),
            };
            assert_eq!(got, expected);
        }
        {
            let got = draw_fortune(&mut seeded_rng(987654321, 123456789, "2025-12-31"));
            let expected = Fortune {
                number: 51,
                rank: "小吉".to_string(),
                waka: (
                    "せせらぎに 魚の跳ねける 朝まだき".to_string(),
                    "ささやかなれど 喜びぞある".to_string(),
                ),
                summary: "ささやかな願いが叶う時運。感謝の心が更なる幸を呼ぶであろう。".to_string(),
                items: vec![
                    ("願望".to_string(), "時を待てば少しずつ叶う".to_string()),
                    (
                        "待人".to_string(),
                        "来る。予定より遅れるであろう".to_string(),
                    ),
                    ("失物".to_string(), "出る。意外な場所から".to_string()),
                    ("旅行".to_string(), "良し。土産運あり".to_string()),
                    ("商売".to_string(), "小さい利が積み重なる".to_string()),
                    ("学問".to_string(), "少しずつ進む。継続が力".to_string()),
                    ("恋愛".to_string(), "小さな進展あり。焦るな".to_string()),
                    ("病気".to_string(), "心配は少ない。休息が薬".to_string()),
                    ("転居".to_string(), "良し。ただし急ぐな".to_string()),
                    ("縁談".to_string(), "良縁は近い。見逃すな".to_string()),
                ],
                format: "normal".to_string(),
            };
            assert_eq!(got, expected);
        }
        {
            let got = draw_fortune(&mut seeded_rng(1, 2, "2026-12-04"));
            let expected = Fortune {
                number: 42,
                rank: "大吉".to_string(),
                waka: (
                    "雲晴れて 峰に光の さしにけり".to_string(),
                    "行く手に花の 香ぞ匂ひける".to_string(),
                ),
                summary:
                    "何事も心のままに運ぶ時運の盛り。ただし驕れば運は逃げるゆえ、謙虚さを忘れるな。"
                        .to_string(),
                items: vec![
                    ("願望".to_string(), "願えば叶う絶好の運気".to_string()),
                    ("待人".to_string(), "来る。思いがけぬ再会あり".to_string()),
                    ("失物".to_string(), "出る。人の手を借りて戻る".to_string()),
                    ("旅行".to_string(), "大いに良し。何処へでも".to_string()),
                    ("商売".to_string(), "大いに利あり。攻めるべし".to_string()),
                    ("学問".to_string(), "実力以上が出せる運気".to_string()),
                    ("恋愛".to_string(), "良縁あり。進展は早い".to_string()),
                    ("病気".to_string(), "速やかに治る。心配なし".to_string()),
                    ("転居".to_string(), "良し。新生活は順調".to_string()),
                    ("縁談".to_string(), "進めて良し。吉日を選べ".to_string()),
                ],
                format: "spicy".to_string(),
            };
            assert_eq!(got, expected);
        }
        {
            let got = draw_fortune(&mut seeded_rng(1320705325686587408, 42, "2026-12-04"));
            let expected = Fortune {
                number: 7,
                rank: "末小吉".to_string(),
                waka: (
                    "暮れ方の 空に一番 星瞬く".to_string(),
                    "大きからねど 確かな光".to_string(),
                ),
                summary: "目立つ幸ではないが、穏やかな日々が待つ時運。足るを知るが吉。".to_string(),
                items: vec![
                    ("願望".to_string(), "今は叶わず。末に兆しあり".to_string()),
                    ("待人".to_string(), "来るが大いに遅れるであろう".to_string()),
                    ("失物".to_string(), "出にくい。出れば僥倖と思え".to_string()),
                    ("旅行".to_string(), "帰路に小さな幸あり".to_string()),
                    ("商売".to_string(), "大きな取引は避け小さく守れ".to_string()),
                    ("学問".to_string(), "成果は望めずとも前進はする".to_string()),
                    (
                        "恋愛".to_string(),
                        "期待し過ぎるな。自然に任せよ".to_string(),
                    ),
                    ("病気".to_string(), "回復は遅いが末に軽くなる".to_string()),
                    (
                        "転居".to_string(),
                        "今の場所でもう少し様子を見よ".to_string(),
                    ),
                    ("縁談".to_string(), "今は整わない。時を待て".to_string()),
                ],
                format: "spicy".to_string(),
            };
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn draw_is_deterministic_per_seed() {
        let a = draw_fortune(&mut seeded_rng(42, 43, "2026-12-04"));
        let b = draw_fortune(&mut seeded_rng(42, 43, "2026-12-04"));
        assert_eq!(a, b);
        assert_eq!(a.items.len(), 10);
        let names: Vec<&str> = a.items.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ITEMS.to_vec());
    }

    #[test]
    fn zero_weight_ranks_never_drawn() {
        for seed in 0..500u64 {
            let f = draw_fortune(&mut CpythonRandom::from_int_seed(seed));
            if f.format == "luxury" {
                assert!(
                    !["半凶", "末凶", "大凶"].contains(&f.rank.as_str()),
                    "luxury で {0} が出た (seed={seed})",
                    f.rank
                );
            }
            if f.format == "gaming" {
                assert_ne!(f.rank, "末凶", "gaming で末凶が出た (seed={seed})");
            }
        }
    }

    #[test]
    fn data_roundtrip_and_format_fallback() {
        let f = draw_fortune(&mut seeded_rng(7, 8, "2026-01-01"));
        let data = f.to_data();
        assert_eq!(Fortune::from_data(data).unwrap(), f);
        // format 無し（旧レコード）→ 通常
        let mut old = f.to_data();
        old.format = None;
        assert_eq!(Fortune::from_data(old).unwrap().format, "normal");
        // 未知の format → 通常
        let mut bogus = f.to_data();
        bogus.format = Some("rainbow".to_string());
        assert_eq!(Fortune::from_data(bogus).unwrap().format, "normal");
        // 空 format → 通常（Python の `or "normal"`）
        let mut empty = f.to_data();
        empty.format = Some(String::new());
        assert_eq!(Fortune::from_data(empty).unwrap().format, "normal");
        // 壊れた waka → None
        let mut broken = f.to_data();
        broken.waka = vec!["片方だけ".to_string()];
        assert!(Fortune::from_data(broken).is_none());
    }

    #[test]
    fn cooldown_tracker_behaviour() {
        let mut t = CooldownTracker::new();
        assert_eq!(t.cooldown_left(1, 2, 100.0), 0.0);
        t.mark_posted(1, 2, 100.0);
        assert_eq!(t.cooldown_left(1, 2, 100.0), 30.0);
        assert_eq!(t.cooldown_left(1, 2, 115.0), 15.0);
        assert_eq!(t.cooldown_left(1, 2, 131.0), -1.0);
        // 別ユーザーは影響を受けない
        assert_eq!(t.cooldown_left(1, 3, 100.0), 0.0);
        assert_eq!(TRIGGER_PHRASE, "おみくじ");
        assert_eq!(COOLDOWN_SECONDS, 30.0);
    }

    #[test]
    fn unlimited_user_check() {
        assert!(is_unlimited_user(1320705325686587408));
        assert!(!is_unlimited_user(12345));
    }
}

impl CpythonRandom {
    /// CPython `random.Random.random()`（[0.0, 1.0) の53bit精度）。
    /// a = next_u32() >> 5、b = next_u32() >> 6 とし、
    /// (a * 67108864.0 + b) / 2^53 を返す（CPython の実装そのまま）。
    pub fn random_f64(&mut self) -> f64 {
        let a = self.next_u32() >> 5;
        let b = self.next_u32() >> 6;
        (a as f64 * 67108864.0 + b as f64) / 9007199254740992.0
    }

    /// CPython `random.Random.uniform(a, b)` = a + (b - a) * random()。
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random_f64()
    }
}
