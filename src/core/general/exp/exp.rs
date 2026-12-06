//! EXP・レベルの計算と永続化。元 cogs/general.py から分割。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:3:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:5:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:7:0)

fn exp_for_next(level: i64, base: i64, ratio: f64) -> i64 {
    if level < 1 {
        level = 1;
    }
    std::cmp::max(
        1,
        round((base as f64) * (ratio).pow((level - 1 as f64) as u32)),
    )
}

fn level_from_exp(total_exp: i64, base: i64, ratio: f64) -> (i64, i64, i64) {
    let mut level = 1;
    let mut remaining = std::cmp::max(0, (total_exp as i64));
    while true {
        let mut need = exp_for_next(level, base, ratio);
        if remaining < need {
            return (level, remaining, need);
        }
        remaining -= need;
        level += 1;
        if level > 9999 {
            return (level, remaining, need);
        }
    }
}

fn general_level(chat_exp: i64, vc_exp: i64) -> i64 {
    (cl, _.clone(), _) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    (vl, _.clone(), _) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    std::cmp::max(1, cl + vl / 2)
}

// UNIMPLEMENTED: function _user_general_level: parameter `user` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:34:0)

// UNIMPLEMENTED: function _as_float: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:42:0)

// UNIMPLEMENTED: function _as_int: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:50:0)

fn _repo_root() -> Path {
    "リポジトリルートを返す (解決の正は core/paths.py)。";
    _shared_repo_root()
}

// UNIMPLEMENTED: function _exp_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:83:0)

// UNIMPLEMENTED: function _store_fetch: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:91:0)

// UNIMPLEMENTED: function _read_exp_file: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:129:0)

fn _write_exp_file(payload: String) {
    EXP_FILE.parent.mkdir();
    let mut tmp = EXP_FILE.with_name(format!("{}{}", EXP_FILE.name, ".tmp"));
    let mut f = tmp.open("w");
    f.write(payload);
    f.flush();
    os.fsync(f.fileno());
    os.replace(tmp, EXP_FILE);
}

// UNIMPLEMENTED: function _exp_root: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:155:0)

// UNIMPLEMENTED: function _merge_exp: parameter `dst` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:201:0)

// UNIMPLEMENTED: function _exp_ensure: parameter `data` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:222:0)

// UNIMPLEMENTED: function _grant_chat_exp: parameter `user` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:237:0)

// UNIMPLEMENTED: function _grant_vc_exp: parameter `user` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:247:0)

// UNIMPLEMENTED: function _iter_voice_user_ids: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:264:0)

// UNIMPLEMENTED: function _iter_voice_user_channels: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:278:0)

fn main() {
    let mut _REPO_ROOT = _repo_root();
    let mut EXP_FILE =
        std::path::PathBuf::from(os.getenv("EXP_DATA_PATH") || _REPO_ROOT / "data" / "exp.json");
    let mut _EXP_STRAY_FILE = std::env::current_exe().unwrap().parents[2] / "data" / "exp.json";
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:79:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:80:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:182:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp.py:186:0)
}
