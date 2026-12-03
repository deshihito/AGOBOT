//! AI TRPG のテーマパック（世界観の差分）と、パックごとの公式シナリオ台本。
//!
//! 元: core/game/trpg/packs.py
//!
//! コアシステム（system）は全テーマ共通。パックは職業・技能差分・任意
//! ルール・語り口だけを持ち、追加はこのファイルへのデータ追加で完結する。
//! 各パックには手書きの公式シナリオを1本ずつ同梱し、AI 生成が使えない
//! 場合のフォールバック台本も兼ねる。

use std::sync::OnceLock;

use super::json::{obj, py_str, Json};

/// NPC（シナリオ台本の登場人物。secret は開示条件を満たすまで GM 文脈にも入れない）。
#[derive(Debug, Clone, PartialEq)]
pub struct Npc {
    pub name: String,
    pub personality: String,
    pub knows: String,
    pub secret: String,
}

impl Npc {
    pub fn to_json(&self) -> Json {
        obj(vec![
            ("name", Json::Str(self.name.clone())),
            ("personality", Json::Str(self.personality.clone())),
            ("knows", Json::Str(self.knows.clone())),
            ("secret", Json::Str(self.secret.clone())),
        ])
    }

    /// Python の dict からの読み込み（欠けたキーは "" 扱い、packs.py の
    /// `npc.get(k, "")` と gm.py の文脈構築に合わせる）。
    pub fn from_json(value: &Json) -> Npc {
        let get = |key: &str| -> String {
            match value.get(key) {
                Some(v) => py_str(v),
                None => String::new(),
            }
        };
        Npc {
            name: get("name"),
            personality: get("personality"),
            knows: get("knows"),
            secret: get("secret"),
        }
    }
}

/// 手がかり（gate は開示条件の説明文）。
#[derive(Debug, Clone, PartialEq)]
pub struct Clue {
    pub id: String,
    pub text: String,
    pub gate: String,
}

impl Clue {
    pub fn to_json(&self) -> Json {
        obj(vec![
            ("id", Json::Str(self.id.clone())),
            ("text", Json::Str(self.text.clone())),
            ("gate", Json::Str(self.gate.clone())),
        ])
    }

    pub fn from_json(value: &Json) -> Clue {
        let get = |key: &str| -> String {
            match value.get(key) {
                Some(v) => py_str(v),
                None => String::new(),
            }
        };
        Clue {
            id: get("id"),
            text: get("text"),
            gate: get("gate"),
        }
    }
}

/// シナリオ台本（パック同梱の公式台本、または AI 生成された台本）。
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub title: String,
    pub premise: String,
    pub handout: String,
    pub locations: Vec<String>,
    pub npcs: Vec<Npc>,
    pub clues: Vec<Clue>,
    pub endings: Vec<String>,
}

impl Scenario {
    pub fn to_json(&self) -> Json {
        obj(vec![
            ("title", Json::Str(self.title.clone())),
            ("premise", Json::Str(self.premise.clone())),
            ("handout", Json::Str(self.handout.clone())),
            (
                "locations",
                Json::Arr(self.locations.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "npcs",
                Json::Arr(self.npcs.iter().map(|n| n.to_json()).collect()),
            ),
            (
                "clues",
                Json::Arr(self.clues.iter().map(|c| c.to_json()).collect()),
            ),
            (
                "endings",
                Json::Arr(self.endings.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }

    /// Python の dict からの読み込み（欠けたキーは空として扱う緩い変換。
    /// session.py は `scenario.get("locations", ["導入"])` 等で読む）。
    pub fn from_json(value: &Json) -> Scenario {
        let str_list = |key: &str| -> Vec<String> {
            match value.get(key).and_then(|v| v.as_arr()) {
                Some(items) => items.iter().map(py_str).collect(),
                None => Vec::new(),
            }
        };
        let get_str = |key: &str| -> String {
            match value.get(key) {
                Some(v) => py_str(v),
                None => String::new(),
            }
        };
        Scenario {
            title: get_str("title"),
            premise: get_str("premise"),
            handout: get_str("handout"),
            locations: str_list("locations"),
            npcs: match value.get("npcs").and_then(|v| v.as_arr()) {
                Some(items) => items.iter().map(Npc::from_json).collect(),
                None => Vec::new(),
            },
            clues: match value.get("clues").and_then(|v| v.as_arr()) {
                Some(items) => items.iter().map(Clue::from_json).collect(),
                None => Vec::new(),
            },
            endings: str_list("endings"),
        }
    }
}

/// テーマパック。
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub tone: String,
    /// 減少型の精神ステータスを使うか（ホラー系で有効）。
    pub mental: bool,
    /// 職業名 → 職業技能リスト（定義順）。
    pub occupations: Vec<(String, Vec<String>)>,
    /// 追加・差し替え技能（名前, (群, 初期値)、定義順）。
    pub extra_skills: Vec<(String, (String, i64))>,
    /// 除外する技能。
    pub remove_skills: Vec<String>,
    pub starting_items: Vec<String>,
    pub scenario: Scenario,
}

impl Pack {
    /// 職業の技能リストを返す（存在しない職業は空）。
    pub fn occupation_skills(&self, occupation: &str) -> &[String] {
        self.occupations
            .iter()
            .find(|(name, _)| name == occupation)
            .map(|(_, skills)| skills.as_slice())
            .unwrap_or(&[])
    }
}

/// パックの表示順（packs.py の PACK_ORDER）。
pub const PACK_ORDER: [&str; 3] = ["modern_mystery", "modern_horror", "fantasy"];

fn npc(name: &str, personality: &str, knows: &str, secret: &str) -> Npc {
    Npc {
        name: name.to_string(),
        personality: personality.to_string(),
        knows: knows.to_string(),
        secret: secret.to_string(),
    }
}

fn clue(id: &str, text: &str, gate: &str) -> Clue {
    Clue {
        id: id.to_string(),
        text: text.to_string(),
        gate: gate.to_string(),
    }
}

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn build_packs() -> Vec<Pack> {
    vec![
        Pack {
            id: "modern_mystery".to_string(),
            name: "現代ミステリ".to_string(),
            tone: "現代日本の街を舞台にした推理もの。語りは端正に、手がかりの提示を丁寧に。".to_string(),
            mental: false,
            occupations: vec![
                ("探偵".into(), strs(&["観察", "聞き耳", "嘘を見抜く", "説得", "追跡"])),
                ("記者".into(), strs(&["聞き耳", "説得", "交渉", "観察", "電子機器"])),
                ("警察官".into(), strs(&["威圧", "観察", "近接戦闘", "射撃", "運転"])),
                ("医師".into(), strs(&["医学", "応急手当", "学問", "観察"])),
                ("エンジニア".into(), strs(&["電子機器", "機械修理", "学問", "鍵開け"])),
                ("学生".into(), strs(&["学問", "第六感", "運動", "交渉"])),
            ],
            extra_skills: vec![],
            remove_skills: vec![],
            starting_items: strs(&["スマートフォン", "メモ帳"]),
            scenario: Scenario {
                title: "消えた依頼人".to_string(),
                premise: "探偵事務所に奇妙な依頼が届いた翌日、依頼人が行方不明になった。最後に目撃されたのは駅前の古い喫茶店。手がかりを集め、依頼人の行方を突き止めるのが目的。".to_string(),
                handout: "依頼文には『明日の同じ時刻、この店で待つ』とだけ書かれていた。差出人の名前はない。".to_string(),
                locations: strs(&["喫茶店ルナ", "駅前の交番", "依頼人のアパート", "川沿いの倉庫"]),
                npcs: vec![
                    npc("喫茶店のマスター", "穏やかだが人の顔をよく覚えている",
                        "依頼人が常連だったこと、昨夜は誰かと待ち合わせていたこと",
                        "依頼人が置いていった封筒を預かっている"),
                    npc("駅員", "事務的だが噂好き",
                        "昨夜の終電前に依頼人らしき人物が北口へ向かったこと", ""),
                ],
                clues: vec![
                    clue("envelope", "マスターが預かる封筒には、倉庫の住所と鍵が入っていた",
                         "マスターの信頼を得るか観察に成功する"),
                    clue("camera", "交番の防犯カメラには、依頼人が倉庫方面の車に乗る映像が残っていた",
                         "交渉か警察官の職業で確認する"),
                ],
                endings: strs(&["倉庫で依頼人を見つけ出し、事情を聞いて解決する",
                                "手がかりを集めきれず、事件は迷宮入りに近づく"]),
            },
        },
        Pack {
            id: "modern_horror".to_string(),
            name: "現代ホラー".to_string(),
            tone: "現代日本の日常に忍び寄る怪異。語りは静かに不穏に、説明しすぎない。".to_string(),
            mental: true,
            occupations: vec![
                ("オカルト研究家".into(), strs(&["学問", "第六感", "観察", "聞き耳"])),
                ("動画配信者".into(), strs(&["交渉", "電子機器", "運動", "第六感"])),
                ("神社の跡取り".into(), strs(&["学問", "第六感", "応急手当", "説得"])),
                ("看護師".into(), strs(&["医学", "応急手当", "観察", "説得"])),
                ("サラリーマン".into(), strs(&["交渉", "運転", "威圧", "電子機器"])),
                ("高校生".into(), strs(&["運動", "隠れる", "第六感", "聞き耳"])),
            ],
            extra_skills: vec![],
            remove_skills: vec![],
            starting_items: strs(&["スマートフォン", "懐中電灯"]),
            scenario: Scenario {
                title: "夜の校舎の噂".to_string(),
                premise: "深夜の旧校舎で撮影するはずだった動画配信の相方が、短いメッセージを残して連絡が途絶えた。旧校舎に入り、相方を探し出すのが目的。夜が明ける前に戻らなければならない。".to_string(),
                handout: "最後のメッセージは『かぞえるな』という三文字だけだった。".to_string(),
                locations: strs(&["旧校舎の昇降口", "音楽室", "理科準備室", "屋上への階段"]),
                npcs: vec![
                    npc("警備員", "気だるげだが旧校舎の噂には顔を曇らせる",
                        "旧校舎では数を数える声が聞こえるという噂",
                        "昔、旧校舎で転落事故があったこと"),
                ],
                clues: vec![
                    clue("count", "数える声は、人数を数えている。数え終わると何かが起きる",
                         "聞き耳か第六感に成功する"),
                    clue("accident", "事故の記録は理科準備室の古いファイルに残っている",
                         "理科準備室を調べる"),
                ],
                endings: strs(&["相方を見つけ、夜明け前に旧校舎を出る",
                                "数え終わる前に逃げ出せなかった者がいる"]),
            },
        },
        Pack {
            id: "fantasy".to_string(),
            name: "ファンタジー冒険".to_string(),
            tone: "剣と魔法の中世ファンタジー。語りは冒険譚らしく勇壮に。".to_string(),
            mental: false,
            occupations: vec![
                ("戦士".into(), strs(&["近接戦闘", "威圧", "運動", "追跡"])),
                ("魔術師".into(), strs(&["魔法", "学問", "第六感", "観察"])),
                ("盗賊".into(), strs(&["鍵開け", "隠れる", "運動", "変装"])),
                ("神官".into(), strs(&["応急手当", "説得", "学問", "第六感"])),
                ("狩人".into(), strs(&["追跡", "射撃", "生存", "隠れる"])),
                ("吟遊詩人".into(), strs(&["説得", "交渉", "嘘を見抜く", "学問"])),
            ],
            extra_skills: vec![
                ("魔法".into(), ("知識・技術".into(), 5)),
                ("生存".into(), ("身体・戦闘".into(), 10)),
            ],
            remove_skills: strs(&["電子機器", "運転"]),
            starting_items: strs(&["たいまつ", "保存食", "ロープ"]),
            scenario: Scenario {
                title: "沈黙の塔".to_string(),
                premise: "辺境の村はずれに立つ塔から、三日前から灯りが消えた。塔に住む賢者に異変が起きたらしい。村長に頼まれ、塔を調べて賢者の安否を確かめるのが目的。".to_string(),
                handout: "村長の話では、塔の周辺では最近、獣が寄りつかなくなっているという。".to_string(),
                locations: strs(&["村の広場", "塔の入口", "塔の書庫", "塔の最上階"]),
                npcs: vec![
                    npc("村長", "心配性で早口",
                        "賢者が何かを研究していたこと",
                        "賢者から『塔に近づくな』と言われていたこと"),
                    npc("門番の青年", "塔を怖がっている",
                        "昨夜、塔の窓に人影を見たこと", ""),
                ],
                clues: vec![
                    clue("shadow", "窓の人影は賢者ではなく、塔に巣食う何かだった",
                         "観察か第六感に成功する"),
                    clue("research", "書庫の研究記録に、塔の下に眠る封印のことが書かれている",
                         "書庫を調べ学問に成功する"),
                ],
                endings: strs(&["賢者を助け出し、塔の異変を収める",
                                "封印が解けかけた塔から、辛くも生還する"]),
            },
        },
    ]
}

/// 全テーマパック（packs.py の PACKS、定義順）。
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(build_packs)
}

/// パックを引く。存在しない id は先頭のパック（PACK_ORDER[0]）に倒す
/// （packs.py の `get_pack`）。
pub fn get_pack(pack_id: &str) -> &'static Pack {
    packs()
        .iter()
        .find(|p| p.id == pack_id)
        .unwrap_or(&packs()[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_order_and_fallback() {
        assert_eq!(PACK_ORDER, ["modern_mystery", "modern_horror", "fantasy"]);
        assert_eq!(packs().len(), 3);
        // Python オラクル: get_pack("nope")["id"] == "modern_mystery"
        assert_eq!(get_pack("nope").id, "modern_mystery");
        assert_eq!(get_pack("fantasy").name, "ファンタジー冒険");
        assert!(get_pack("modern_horror").mental);
        assert!(!get_pack("modern_mystery").mental);
    }

    #[test]
    fn scenario_roundtrip_json() {
        for pack in packs() {
            let scenario = &pack.scenario;
            assert_eq!(&Scenario::from_json(&scenario.to_json()), scenario);
        }
    }

    #[test]
    fn scenario_from_json_defaults() {
        let scenario = Scenario::from_json(&Json::Obj(vec![]));
        assert_eq!(scenario.title, "");
        assert!(scenario.locations.is_empty());
    }
}
