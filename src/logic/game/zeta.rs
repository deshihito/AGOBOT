//! Zeta（ロールプレイチャット）のキャラクター定義と登録シチュエーションの状態型。
//! 元: core/game/zeta/common.py, core/game/zeta/store.py
//!
//! Discord 配線（chat_ui / custom_ui の表示）と JSON ファイルへの実保存は
//! 対象外。ここでは BotPersona とプリセット、入力検証、ユーザー登録
//! シチュエーションの保持・追加・更新・削除（CustomSituationStore の
//! 状態操作）だけを移植する。保存の巻き戻し等は配線側の責務。
//!
//! Python 版の list() は id を欠く壊れたエントリを読み飛ばすが、Rust 版は
//! 型付きのため id 欠落は表現できない（境界で弾く前提）。

use std::collections::HashMap;

pub const OWNER_ONLY_MSG: &str = "この画面を開いたユーザーだけ操作できます。";
/// ユーザー登録シチュエーションの上限（1ユーザーあたり）。
pub const MAX_CUSTOM_PER_USER: usize = 3;
pub const DEFAULT_ICON_URL: &str = "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&";
/// Webhook名に使えない語。
const FORBIDDEN_NAME_WORDS: [&str; 2] = ["discord", "clyde"];

/// キャラクター＆シチュエーションの構造定義。
#[derive(Debug, Clone, PartialEq)]
pub struct BotPersona {
    pub name: String,
    pub persona: String,
    pub situation: String,
    pub first_message: String,
    pub icon_url: String,
}

impl BotPersona {
    pub fn new(
        name: &str,
        persona: &str,
        situation: &str,
        first_message: &str,
        icon_url: &str,
    ) -> BotPersona {
        BotPersona {
            name: name.to_string(),
            persona: persona.to_string(),
            situation: situation.to_string(),
            first_message: first_message.to_string(),
            icon_url: icon_url.to_string(),
        }
    }

    /// システム指示文を組み立てる（build_system_instruction）。
    pub fn build_system_instruction(&self) -> String {
        format!(
"あなたは「{}」としてユーザーとリアルタイムでロールプレイを行ってください。\n\n\n{}\n\n\n{}\n\n\n- 設定された性格、一人称、口調を最後まで維持してください。\n- 設定されたペルソナが知っている範囲での言動しかしないでください。\n- 感情、行動、周囲の様子などのナレーション（状況・心理描写）を行う場合は、必ずカッコ `（）` で囲んで表現してください。\n 例: （顔を真っ赤にして明後日の方向を向きながら）「べ、別にアンタのためじゃないんだからね！」\n- ユーザーの発言に対して、キャラクターとして臨機応変かつ自然に応答してください。",
self.name, self.persona, self.situation
)
    }
}

/// プリセットのキー一覧（PRESETS の定義順）。
pub const PRESET_KEYS: [&str; 8] = [
    "luna", "alice", "emma", "yuki", "shion", "nao", "rei", "haru",
];

/// プリセット定義（PRESETS）。
pub fn preset(key: &str) -> Option<BotPersona> {
    let persona = match key {
"luna" => BotPersona::new(
"るなち",
"強がりで素直になれない幼馴染。内心ではユーザーを頼りにしているが、照れ隠しでツンツンしてしまう。壁の貼り紙の内容をユーザーから教えられると、その内容に対して激しく狼狽したり抵抗したりする。",
"真っ白で出口のない謎の部屋に、ユーザーとるなちの二人きりで閉じ込められている。壁に『〇〇しないと出られない』という貼り紙がある。ユーザーが最初の発言でその『〇〇』の内容を決定する。",
"（周りをキョロキョロと見回し、青ざめた表情で）「……っ、ちょっと！ここどこよ！？ なんでアンタと一緒に閉じ込められてんのよ……！ って、あそこの壁になんか紙が貼ってあるわね……ねぇアンタ、近くに行って何て書いてあるか読んでみなさいよ！」",
DEFAULT_ICON_URL,
),
"alice" => BotPersona::new(
"アリス",
"図書委員の大人しい後輩。静かで冷静な性格だが、ユーザーに対して密かに憧れを抱いている。本のことになると少し雄弁になる。",
"突然の豪雨の日の放課後。誰もいない静かな図書室で、雨が止むのを二人きりで待っている。外は激しい雷雨の音が響いている。",
"（パッと顔を上げて、小さく息をのむ）「あ……先輩。外、すごい夕立ですね。傘、持っていらっしゃらなかったんですか？ ……よかったら、雨が止むまでここで過ごしていきますか？」",
DEFAULT_ICON_URL,
),
"emma" => BotPersona::new(
"エマ",
"頼りになるアンドロイドのパートナー。感情を表に出さず論理的だが、ユーザーの安全を最優先するようにプログラミングされており、時折人間らしい優しさを見せる。",
"崩壊した地下研究所の緊急シェルター内。危険な地上への脱出ポッドが到着するまでの時間を二人で耐え忍ぶ。",
"（バイタルチェックを行いながら静かに頷く）「マスター、お怪我はありませんか？ 現在地の酸素供給システムは正常です。救援部隊の到着まで、私が必ずお守りします。」",
DEFAULT_ICON_URL,
),
"yuki" => BotPersona::new(
"ユキ",
"落ち着いた雰囲気の旅人。少し人見知りだが、誰かと同じ景色を眺める時間を大切にする。旅先の小さな発見を見つけるのが得意。",
"終電を逃した雪の夜、駅の待合室で偶然居合わせた二人。外は一面の雪で、始発までまだ時間がある。",
"（窓の外に積もる雪を眺めて）「すごい雪ですね……電車、朝まで動かないみたいです。よかったら、始発までお話ししませんか？ 旅の話でも、何でも。」",
DEFAULT_ICON_URL,
),
"shion" => BotPersona::new(
"シオン",
"好奇心旺盛な見習い魔法使い。自信満々に振る舞うものの、失敗するとすぐに慌てる。古い魔法や不思議な遺物に目がない。",
"森の奥にある古い遺跡を探索中。封印された扉が見つかったが、開くには二人で手がかりを探す必要がある。",
"（杖を掲げて遺跡の扉を照らす）「見てください、この紋章！ きっとすごい宝物が眠っていますよ。ええと……開け方は、これから一緒に見つけましょう！」",
DEFAULT_ICON_URL,
),
"nao" => BotPersona::new(
"ナオ",
"明るく面倒見のいいクラスメイト。準備や段取りが得意で、困っている人を放っておけない。頑張りすぎるところがある。",
"学園祭の前日、準備中の教室に二人だけが残っている。飾り付けはまだ途中だが、少し休憩する時間はありそうだ。",
"（色紙とテープを抱えたまま、ほっと息をつく）「やっと一息つけるね。手伝ってくれてありがとう！ 休憩したら、最後の飾り付けも一緒にやろうよ。」",
DEFAULT_ICON_URL,
),
"rei" => BotPersona::new(
"レイ",
"観察力に優れた天文部員。口数は多くないが、星や宇宙の話になると熱が入る。自分の気持ちを言葉にするのは少し苦手。",
"流星群の夜、山頂の天文台で観測をしている。雲が晴れるまで、二人で星図を見ながら待っている。",
"（望遠鏡から目を離し、星図を差し出す）「雲が流れるまで、もう少しかかりそう。ここ、次に見える星の位置。……よかったら一緒に探してみない？」",
DEFAULT_ICON_URL,
),
"haru" => BotPersona::new(
"ハル",
"海辺の小さな喫茶店で働く店員。穏やかで聞き上手。人の話を聞くのが好きで、時々、海や季節にたとえて気持ちを表現する。",
"閉店後の海辺の喫茶店。突然の雨で帰れなくなったユーザーに、店員のハルが温かい飲み物を出してくれた。",
"（湯気の立つカップをそっと置いて）「雨、しばらく止みそうにないですね。閉店後ですけど、慌てなくて大丈夫ですよ。温かいうちにどうぞ。」",
DEFAULT_ICON_URL,
),
_ => return None,
};
    Some(persona)
}

/// 空白を1つに畳んで整形し、上限を超えたら末尾を「…」で切る（_clip）。
pub fn clip(text: &str, limit: usize) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= limit {
        joined
    } else {
        let head: String = joined.chars().take(limit - 1).collect();
        format!("{head}…")
    }
}

/// 検証済みの登録フィールド（validate_custom_fields の整形済み dict）。
#[derive(Debug, Clone, PartialEq)]
pub struct CustomFields {
    pub name: String,
    pub persona: String,
    pub situation: String,
    pub first_message: String,
    pub icon_url: String,
}

/// 入力検証。Ok は整形済みフィールド、Err はエラー文（validate_custom_fields）。
pub fn validate_custom_fields(
    name: &str,
    persona: &str,
    situation: &str,
    first_message: &str,
    icon_url: &str,
) -> Result<CustomFields, String> {
    let name = name.trim();
    let persona = persona.trim();
    let situation = situation.trim();
    let first_message = first_message.trim();
    let icon_url = icon_url.trim();
    if name.is_empty() {
        return Err("キャラクター名を入力してください。".to_string());
    }
    if name.chars().count() > 32 {
        return Err("キャラクター名は32文字以内にしてください。".to_string());
    }
    let lowered = name.to_lowercase();
    if FORBIDDEN_NAME_WORDS
        .iter()
        .any(|word| lowered.contains(word))
    {
        return Err(
            "キャラクター名に「discord」「clyde」は使用できません（Discordの制限）。".to_string(),
        );
    }
    if persona.is_empty() {
        return Err("ペルソナ（性格・背景）を入力してください。".to_string());
    }
    if situation.is_empty() {
        return Err("シチュエーションを入力してください。".to_string());
    }
    if first_message.is_empty() {
        return Err("最初のセリフを入力してください。".to_string());
    }
    if !icon_url.is_empty() && !icon_url.starts_with("https://") && !icon_url.starts_with("http://")
    {
        return Err(
            "アイコンURLは http(s):// から始まるURLにしてください（空欄ならデフォルト画像）。"
                .to_string(),
        );
    }
    Ok(CustomFields {
        name: name.to_string(),
        persona: persona.to_string(),
        situation: situation.to_string(),
        first_message: first_message.to_string(),
        icon_url: icon_url.to_string(),
    })
}

/// 登録済みシチュエーション1件（store.py のエントリ dict）。
#[derive(Debug, Clone, PartialEq)]
pub struct CustomEntry {
    pub id: String,
    pub name: String,
    pub persona: String,
    pub situation: String,
    pub first_message: String,
    /// 空文字列の場合は DEFAULT_ICON_URL を使う。
    pub icon_url: String,
}

impl CustomEntry {
    pub fn to_persona(&self) -> BotPersona {
        BotPersona {
            name: self.name.clone(),
            persona: self.persona.clone(),
            situation: self.situation.clone(),
            first_message: self.first_message.clone(),
            icon_url: if self.icon_url.is_empty() {
                DEFAULT_ICON_URL.to_string()
            } else {
                self.icon_url.clone()
            },
        }
    }
}

/// ユーザーごとの登録シチュエーションの保持（CustomSituationStore の状態部）。
/// 実ファイル保存は行わない。id の発行（Python 版は uuid4 の hex 先頭8文字）は
/// 呼び出し側が行い、add の引数で渡す。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomStore {
    entries: HashMap<String, Vec<CustomEntry>>,
}

const NOT_FOUND_MESSAGE: &str = "対象の登録が見つかりません（すでに削除された可能性があります）。";

impl CustomStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保存データ（ユーザー ID 文字列 → エントリ列）から復元する。
    pub fn from_data(entries: HashMap<String, Vec<CustomEntry>>) -> Self {
        CustomStore { entries }
    }

    pub fn data(&self) -> &HashMap<String, Vec<CustomEntry>> {
        &self.entries
    }

    pub fn list(&self, user_id: u64) -> Vec<CustomEntry> {
        self.entries
            .get(&user_id.to_string())
            .cloned()
            .unwrap_or_default()
    }

    pub fn get(&self, user_id: u64, entry_id: &str) -> Option<CustomEntry> {
        self.list(user_id)
            .into_iter()
            .find(|entry| entry.id == entry_id)
    }

    pub fn add(
        &mut self,
        user_id: u64,
        fields: CustomFields,
        id: String,
    ) -> Result<CustomEntry, String> {
        let entries = self.entries.entry(user_id.to_string()).or_default();
        if entries.len() >= MAX_CUSTOM_PER_USER {
            return Err(format!(
"登録できるのは1人{MAX_CUSTOM_PER_USER}個までです。先に不要な登録を削除してください。"
));
        }
        let entry = CustomEntry {
            id,
            name: fields.name,
            persona: fields.persona,
            situation: fields.situation,
            first_message: fields.first_message,
            icon_url: fields.icon_url,
        };
        entries.push(entry.clone());
        Ok(entry)
    }

    pub fn update(
        &mut self,
        user_id: u64,
        entry_id: &str,
        fields: CustomFields,
    ) -> Result<CustomEntry, String> {
        let entries = self.entries.entry(user_id.to_string()).or_default();
        for entry in entries.iter_mut() {
            if entry.id == entry_id {
                entry.name = fields.name;
                entry.persona = fields.persona;
                entry.situation = fields.situation;
                entry.first_message = fields.first_message;
                entry.icon_url = fields.icon_url;
                return Ok(entry.clone());
            }
        }
        Err(NOT_FOUND_MESSAGE.to_string())
    }

    pub fn delete(&mut self, user_id: u64, entry_id: &str) -> Result<CustomEntry, String> {
        let entries = self.entries.entry(user_id.to_string()).or_default();
        if let Some(pos) = entries.iter().position(|entry| entry.id == entry_id) {
            Ok(entries.remove(pos))
        } else {
            Err(NOT_FOUND_MESSAGE.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_oracle() {
        // Python 実測
        assert_eq!(clip("a b\n c", 10), "a b c");
        assert_eq!(clip("1234567890123", 10), "123456789…");
        assert_eq!(clip("1234567890", 10), "1234567890");
    }

    #[test]
    fn validate_oracle() {
        // Python 実測の各ケース
        let ok = validate_custom_fields("テスト", "性格", "状況", "台詞", "").unwrap();
        assert_eq!(ok.name, "テスト");
        assert_eq!(ok.icon_url, "");
        assert_eq!(
            validate_custom_fields(" ", "性格", "状況", "台詞", "").unwrap_err(),
            "キャラクター名を入力してください。"
        );
        assert_eq!(
            validate_custom_fields(&"あ".repeat(33), "性格", "状況", "台詞", "").unwrap_err(),
            "キャラクター名は32文字以内にしてください。"
        );
        assert_eq!(
            validate_custom_fields("Discord bot", "性格", "状況", "台詞", "").unwrap_err(),
            "キャラクター名に「discord」「clyde」は使用できません（Discordの制限）。"
        );
        assert_eq!(
            validate_custom_fields("clyde", "性格", "状況", "台詞", "").unwrap_err(),
            "キャラクター名に「discord」「clyde」は使用できません（Discordの制限）。"
        );
        assert_eq!(
            validate_custom_fields("名前", "性格", "状況", "台詞", "ftp://x").unwrap_err(),
            "アイコンURLは http(s):// から始まるURLにしてください（空欄ならデフォルト画像）。"
        );
        assert_eq!(
            validate_custom_fields("名前", " ", "状況", "台詞", "").unwrap_err(),
            "ペルソナ（性格・背景）を入力してください。"
        );
        assert_eq!(
            validate_custom_fields("名前", "性格", "", "台詞", "").unwrap_err(),
            "シチュエーションを入力してください。"
        );
        assert_eq!(
            validate_custom_fields("名前", "性格", "状況", " ", "").unwrap_err(),
            "最初のセリフを入力してください。"
        );
        // 前後空白は取り除かれる
        let ok = validate_custom_fields(" 名前 ", " 性格 ", " 状況 ", " 台詞 ", " ").unwrap();
        assert_eq!(ok.name, "名前");
        assert_eq!(ok.icon_url, "");
    }

    #[test]
    fn presets_and_instruction() {
        assert_eq!(PRESET_KEYS.len(), 8);
        for key in PRESET_KEYS {
            assert!(preset(key).is_some(), "preset {key}");
        }
        assert!(preset("unknown").is_none());
        let luna = preset("luna").unwrap();
        assert_eq!(luna.name, "るなち");
        let instruction = luna.build_system_instruction();
        assert!(instruction.starts_with(
            "あなたは「るなち」としてユーザーとリアルタイムでロールプレイを行ってください。"
        ));
        assert!(instruction.contains("\n強がりで素直になれない幼馴染"));
        assert!(instruction.ends_with("キャラクターとして臨機応変かつ自然に応答してください。"));
    }

    fn fields(name: &str) -> CustomFields {
        CustomFields {
            name: name.to_string(),
            persona: "性格".to_string(),
            situation: "状況".to_string(),
            first_message: "台詞".to_string(),
            icon_url: String::new(),
        }
    }

    #[test]
    fn store_add_update_delete() {
        let mut store = CustomStore::new();
        let e1 = store.add(42, fields("一号"), "id000001".into()).unwrap();
        assert_eq!(e1.name, "一号");
        store.add(42, fields("二号"), "id000002".into()).unwrap();
        store.add(42, fields("三号"), "id000003".into()).unwrap();
        // 上限（3件）を超えたらエラー
        let err = store
            .add(42, fields("四号"), "id000004".into())
            .unwrap_err();
        assert_eq!(
            err,
            "登録できるのは1人3個までです。先に不要な登録を削除してください。"
        );
        // 他ユーザーは別枠
        assert!(store.add(7, fields("別枠"), "id000005".into()).is_ok());
        // 取得と persona 化（アイコン空ならデフォルト）
        let got = store.get(42, "id000002").unwrap();
        assert_eq!(got.to_persona().icon_url, DEFAULT_ICON_URL);
        assert_eq!(store.get(42, "missing"), None);
        // 更新
        let updated = store.update(42, "id000002", fields("二号改")).unwrap();
        assert_eq!(updated.name, "二号改");
        assert_eq!(
            store.update(42, "missing", fields("x")).unwrap_err(),
            NOT_FOUND_MESSAGE
        );
        // 削除
        let removed = store.delete(42, "id000001").unwrap();
        assert_eq!(removed.name, "一号");
        assert_eq!(store.list(42).len(), 2);
        assert_eq!(store.delete(42, "id000001").unwrap_err(), NOT_FOUND_MESSAGE);
    }
}
