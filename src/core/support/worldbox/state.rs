//! WORLD BOX 状態パネルの表示行を作る純粋ロジック（discord 非依存）。
//!
//! Web が bot_kv に書いたレコード（worldbox_profiles / worldbox_presence /
//! worldbox_save / worldbox_nations）から、Discord パネルの表示行を組み立てる。

// from __future__ import annotations (compile-time only)

// import json (mapped)

// typing import (Any, Optional) (erased)

pub const PROFILES_NS: &str = "worldbox_profiles";

pub const PRESENCE_NS: &str = "worldbox_presence";

pub const SAVE_NS: &str = "worldbox_save";

pub const NATIONS_NS: &str = "worldbox_nations";

pub const ROLE_NAMES: &[(&str, &str)] = &[
    ("free", "自由人"),
    ("blade", "剣士"),
    ("guard", "守護"),
    ("scout", "斥候"),
    ("miner", "採掘者"),
    ("medic", "薬師"),
    ("teleporter", "テレポーター"),
];

// UNIMPLEMENTED: function `_as_dict` has unannotated parameter(s): raw (core/support/worldbox/state.py:28:0)

// UNIMPLEMENTED: function `build_state_lines` has unannotated parameter(s): profile, presence, save (core/support/worldbox/state.py:40:0)

fn main() {}
