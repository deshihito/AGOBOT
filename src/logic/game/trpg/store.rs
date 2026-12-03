//! AI TRPG のキャラシート保存のうち、メモリ上の状態ロジック。
//!
//! 元: core/game/trpg/store.py
//!
//! ユーザー×テーマパック単位でシートを保持する。キーは
//! `"{user_id}:{pack_id}"`（store.py の `_key`）。
//!
//! 対象外（配線側の責務）: JSON ファイルへの読み書きそのもの
//! （tmp→replace の原子差し替え、壊れたファイルの握りつぶし、
//! パス決定）。ここでは読み込み済みデータの解釈（dict でない値の
//! 読み飛ばし）と get / put / delete の意味論だけを移植する。

use super::json::Json;
use super::system::Character;

/// キャラシートのメモリストア。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CharacterStore {
    /// キー → シート（挿入順。Python の dict と同じ）。
    data: Vec<(String, Character)>,
}

impl CharacterStore {
    pub fn new() -> CharacterStore {
        CharacterStore { data: Vec::new() }
    }

    /// store.py の `_key`。
    pub fn key(user_id: i64, pack_id: &str) -> String {
        format!("{user_id}:{pack_id}")
    }

    /// 読み込み済み JSON から構築する。値がシートとして読めない
    /// エントリは読み飛ばす（Python 版の `isinstance(v, dict)` フィルタ相当）。
    pub fn from_json(value: &Json) -> CharacterStore {
        let mut store = CharacterStore::new();
        if let Some(entries) = value.as_obj() {
            for (key, v) in entries {
                if let Some(character) = Character::from_json(v) {
                    store.data.push((key.clone(), character));
                }
            }
        }
        store
    }

    /// 保存用 JSON（キー → シート）。
    pub fn to_json(&self) -> Json {
        Json::Obj(
            self.data
                .iter()
                .map(|(k, c)| (k.clone(), c.to_json()))
                .collect(),
        )
    }

    pub fn get(&self, user_id: i64, pack_id: &str) -> Option<Character> {
        let key = Self::key(user_id, pack_id);
        self.data
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, c)| c.clone())
    }

    /// シートを保存する。キーはシート自身の pack_id から決まる。
    pub fn put(&mut self, user_id: i64, character: &Character) {
        let key = Self::key(user_id, &character.pack_id);
        if let Some(slot) = self.data.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = character.clone();
        } else {
            self.data.push((key, character.clone()));
        }
    }

    /// シートを消す。消えたら true。
    pub fn delete(&mut self, user_id: i64, pack_id: &str) -> bool {
        let key = Self::key(user_id, pack_id);
        if let Some(pos) = self.data.iter().position(|(k, _)| *k == key) {
            self.data.remove(pos);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::trpg::json::parse_json_str;
    use crate::logic::game::trpg::packs::get_pack;
    use crate::logic::game::trpg::system::create_character;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn sample_character() -> Character {
        let mut rng = StdRng::seed_from_u64(1);
        create_character(
            "佐藤",
            "看護師",
            "",
            get_pack("modern_horror"),
            &[],
            None,
            &mut rng,
        )
    }

    #[test]
    fn key_format() {
        assert_eq!(CharacterStore::key(111, "fantasy"), "111:fantasy");
    }

    #[test]
    fn put_get_delete() {
        let mut store = CharacterStore::new();
        let character = sample_character();
        assert!(store.get(111, "modern_horror").is_none());
        store.put(111, &character);
        assert_eq!(store.get(111, "modern_horror"), Some(character.clone()));
        // 別パックでは引けない
        assert!(store.get(111, "fantasy").is_none());
        // 上書き
        let mut renamed = character.clone();
        renamed.name = "佐藤改".to_string();
        store.put(111, &renamed);
        assert_eq!(store.get(111, "modern_horror").unwrap().name, "佐藤改");
        // 削除は1回だけ成功
        assert!(store.delete(111, "modern_horror"));
        assert!(!store.delete(111, "modern_horror"));
    }

    #[test]
    fn from_json_skips_broken_entries() {
        // Python 版 _load: dict でない値は読み飛ばす。
        let raw = parse_json_str(
            r#"{"111:modern_horror": {"name": "佐藤", "occupation": "看護師", "background": "", "pack_id": "modern_horror", "abilities": {}, "skills": {}, "max_hp": 10, "hp": 10, "dodge": 25, "items": []}, "broken": 42}"#,
        )
        .unwrap();
        let store = CharacterStore::from_json(&raw);
        assert_eq!(store.get(111, "modern_horror").unwrap().name, "佐藤");
        let back = CharacterStore::from_json(&store.to_json());
        assert_eq!(back, store);
    }
}
