//! 人狼の AI補完: 空き席を AI プレイヤーが埋める仕組み（MVP）。
//!
//! 設計の正は docs ではなく仕様書（ai-jinrou-min-spec.md）だが、要点はここにも残す:
//!
//! - 新規ゲームではなく、既存人狼の募集オプション。AI補完 ON の試合は
//!   7人固定（人間最低2人）で、不足分を仮想プレイヤー（AI席）が埋める。
//! - AI席は実在ユーザーの ID を使わない内部 ID を持つ。DM・メンション・
//!   発言制限などの Discord 権限制御の対象にはならず、私的情報（役職・
//!   占い結果など）は ``game.ai_private`` に直接書く。誰が AI かは表示名と
//!   メンション（🤖付き）で常時分かるようにする（実在ユーザーに化けない）。
//! - 生成は DeepAI Code ルート（free-only はルート側が担保）。AI ごとに
//!   個別コールして並列実行し、文脈は「公開情報＋その AI の私的情報だけ」
//!   に隔離する。一括生成（1コールで全 AI 分を書く）は情報漏洩のため禁止。
//! - LLM が失敗・タイムアウト・不正な JSON を返しても、定型フォールバック
//!   （§6.4）でその場面を済ませ、試合は止めない。
//! - 既存の d1 代打ち（core/game/hub/autoplay.py）とは別物で、混ぜない。
//!   代打ち側は AI席をスキップする（autoplay.py 側の対応参照）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:20:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:22:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:24:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:25:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:29:0)

// UNIMPLEMENTED: import core.game.jinrou.common (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:30:0)

const TARGET_PLAYERS: i64 = 7;

const MIN_HUMANS: i64 = 2;

const ROLE_PRESET: &[&str] = &[
    "人狼",
    "人狼",
    "占い師",
    "霊媒師",
    "騎士",
    "一般通過あごむに",
    "一般通過あごむに",
];

const SPEECH_MAX_CHARS: i64 = 120;

const MEMO_MAX_CHARS: i64 = 80;

const GLOBAL_CALL_LIMIT: i64 = 8;

const _PREFERRED_MODEL_HINT: &str = "claude-haiku";

const NIGHT_ROLES: (&str, &str, &str) = ("人狼", "占い師", "騎士");

const PERSONAS: &[&[(&str, &str)]] = &[
    &[
        ("name", "ルル"),
        ("style", "論理派"),
        ("tone", "冷静で簡潔。根拠を挙げて話す"),
    ],
    &[
        ("name", "ゴン"),
        ("style", "大胆"),
        ("tone", "強気で短文。早めに疑いを口にする"),
    ],
    &[
        ("name", "ミミ"),
        ("style", "感情派"),
        ("tone", "やわらかく、相手の反応をよく見る"),
    ],
    &[
        ("name", "タロ"),
        ("style", "慎重"),
        ("tone", "断定を避け、様子を見ながら話す"),
    ],
    &[
        ("name", "ハナ"),
        ("style", "論理派"),
        ("tone", "投票の流れを重視して整理する"),
    ],
    &[
        ("name", "ジロ"),
        ("style", "便乗しがち"),
        ("tone", "場の空気に乗りやすく、同意が多い"),
    ],
    &[
        ("name", "キキ"),
        ("style", "感情派"),
        ("tone", "明るく率直。思ったことをすぐ言う"),
    ],
    &[
        ("name", "ポポ"),
        ("style", "慎重"),
        ("tone", "おっとり。確認しながら進める"),
    ],
    &[
        ("name", "サブ"),
        ("style", "大胆"),
        ("tone", "自信家。リードを取りたがる"),
    ],
];

const _STRENGTH_PATTERN: &[&str] = &["強", "中", "弱", "中", "弱", "強", "中"];

// UNIMPLEMENTED: class VirtualPlayer: field `bot` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:67:0)

// UNIMPLEMENTED: function is_ai: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:93:0)

// UNIMPLEMENTED: function ai_seat_ids: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:97:0)

// UNIMPLEMENTED: function has_ai_seats: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:101:0)

// UNIMPLEMENTED: function player_name: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:105:0)

// UNIMPLEMENTED: function _alive: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:112:0)

// UNIMPLEMENTED: function _name_map: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:116:0)

// UNIMPLEMENTED: function fill_seats: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:128:0)

// UNIMPLEMENTED: function assign_preset_roles: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:162:0)

// UNIMPLEMENTED: function build_context: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:176:0)

const _SCENE_INSTRUCTIONS: &[(&str, &str)] = &[("discussion", "昼の議論です。発言を1つ返してください。speech は120字以内、誰を怪しんでいるか・どう動くつもりかを含めてください。役職を名乗る（CO）場合は claim にその内容を書いてください。"), ("vote", "投票フェーズです。追放したい相手を target_name で1人選んでください（自分以外）。"), ("night", "夜フェーズです。自分の役職の夜行動の対象を target_name で1人選んでください（自分以外）。")];

// UNIMPLEMENTED: function build_messages: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:235:0)

// UNIMPLEMENTED: function _global_semaphore: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:260:0)

// UNIMPLEMENTED: function parse_response: parameter `legal_names` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:298:0)

// UNIMPLEMENTED: function suspicion_counts: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:347:0)

// UNIMPLEMENTED: function _claimed_seer_ids: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:359:0)

// UNIMPLEMENTED: function fallback_target: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:370:0)

const _SPEECH_TEMPLATES: &[&str] = &[
    "{suspect}さんの動きが少し気になっています。投票の流れを見ても引っかかりました。",
    "私は{suspect}さんが怪しいと思っています。昨日の発言と票の入り方が合っていません。",
    "{suspect}さん、もう少し自分の考えを聞かせてください。今のままだと疑います。",
    "決めきれていませんが、現時点では{suspect}さんが一番怪しく見えます。",
];

// UNIMPLEMENTED: function fallback_speech: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:409:0)

// UNIMPLEMENTED: function _record_fallback: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:417:0)

// UNIMPLEMENTED: function _save_memo: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:425:0)

// UNIMPLEMENTED: function _set_seer_action: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:436:0)

// UNIMPLEMENTED: function _set_knight_action: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:448:0)

// UNIMPLEMENTED: function apply_night_fallbacks: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:456:0)

// UNIMPLEMENTED: function apply_vote_fallbacks: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:574:0)

fn main() {
    let mut logger = logging::getLogger("cogs.jinrou");
    let mut AI_ID_BASE = -(10).pow(18 as u32);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:256:0)
    let mut _semaphore_loop = ();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:269:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:284:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:336:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:487:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:533:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/jinrou/ai_fill.py:585:0)
}
