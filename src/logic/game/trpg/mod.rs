//! AI TRPG（d100 技能％型）の純粋ロジック（Discord 非依存）。
//!
//! 元: core/game/trpg/（system.py / packs.py / session.py / gm.py / store.py）
//!
//! 構成:
//! - json: 同梱の最小 JSON 型とパーサ/シリアライザ（dict の挿入順と
//!   int/float の区別を保つ。GM 応答や保存形式の解釈に使う）
//! - system: コアシステム。ダイス、成功度（クリティカル/ハード/成功/
//!   失敗/ファンブル）の確定、能力値生成、キャラ作成、シート文面
//! - packs: テーマパック（現代ミステリ/現代ホラー/ファンタジー）と
//!   パック同梱の公式シナリオ台本
//! - session: セッション状態。宣言の受付、判定要求の検証と確定、
//!   GM の状態変更デルタのホワイトリスト適用、手がかり開示、保存形式
//! - gm: GM 層の純粋部。応答 JSON の取り出しと正規化、解決用文脈の
//!   構築（秘密は解禁分だけ含める）、AI 不在時の定型解決
//! - store: キャラシート保存のメモリ上の意味論（キー・get/put/delete）
//!
//! 対象外（配線・実行側の責務）:
//! - Discord 層（cog.py の募集パネル・キャラ作成フロー・GM 進行ボタン）
//! - LLM 呼び出しとモデル選択（gm.py の非同期実行部、シナリオ生成）
//! - ファイル保存そのもの（store.py の原子差し替え、game_restore 連携）
//!
//! Python 版との主な差分:
//! - dict は挿入順を保つ Vec、キャラシート等は型付き構造体で表す。
//! - 乱数は呼び出し側が渡す `rand::Rng` で引く（Python 版は
//!   random.Random の注入。乱数列自体は一致しない）。
//! - session.set_pending_checks の modifier 変換不能値は Python 版では
//!   例外になるが、こちらは 0 に倒す。locations が空のシナリオも
//!   Python 版は IndexError になるが、こちらは「導入」に倒す。

pub mod gm;
pub mod json;
pub mod packs;
pub mod session;
pub mod store;
pub mod system;

pub use gm::{
    build_resolve_messages, fallback_resolution, normalize_resolution, parse_gm_json,
    scenario_context, ChatMessage, GmResolution,
};
pub use packs::{get_pack, packs, Clue, Npc, Pack, Scenario, PACK_ORDER};
pub use session::{CheckRequest, CheckResult, Declaration, Phase, TrpgSession, MAX_PLAYERS};
pub use store::CharacterStore;
pub use system::{
    abilities_text, create_character, dodge_for, full_sheet_text, is_success, max_hp_for,
    roll_abilities, roll_d100, roll_dice, sheet_text, skill_table_for_pack, success_level,
    Character, Level, SkillTable, ABILITIES, CORE_SKILLS, INTEREST_BONUS, MAX_REROLLS,
    OCCUPATION_BONUS, SKILL_CAP,
};
