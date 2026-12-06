//! 経済リセット（インフレ対策A案のデプロイ後に1回だけ行う初期化、owner 用）。
//!
//! A案（ギャンブル配当のバンクロール原資化）のデプロイ確認後に、Bot を
//! 止めた状態で実行する。やること:
//!
//! - users テーブル（config.db_api）の全行を balance=RESET_BALANCE / debt=0 に
//! - data/economy_pool.json を pool=RESET_POOL / treasury=0 / 累計カウンタ全0 /
//!   last_release_date=実行日 に
//! - data/gambling.json の sessions と duels を空に（進行中ベットは残高
//!   リセット自体が精算に代わるため返金せず破棄する。users 側の内部状態は保持）
//!
//! コイン以外の資産（トークン保有・アイテム等）は触らない。
//!
//! 使い方（Bot の設置ディレクトリで、Bot と同じ環境変数・.env を読める状態で）:
//!
//!     python -m tools.economy_reset            # dry-run（既定、書き込みなし）
//!     python -m tools.economy_reset --apply    # バックアップを取って適用
//!     python -m tools.economy_reset --restore <backup-dir>  # バックアップから復元
//!
//! --apply は冪等: 既にリセット後の状態なら何も書かずにその旨を表示する。
//! バックアップは --backup-dir で指定でき、既定は
//! ~/BOT-backups/economy-reset-<日時>/ に users.json（全行）/
//! economy_pool.json / gambling.json / meta.json を保存する。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:26:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:28:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:31:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:33:0)

const RESET_BALANCE: i64 = 10000;

const RESET_POOL: i64 = 100000;

const PAGE_SIZE: i64 = 1000;

const _POOL_RESET_KEYS: (&str, &str, &str, &str, &str, &str, &str) = (
    "treasury",
    "total_recycled",
    "total_paid",
    "total_released",
    "total_boosted",
    "lottery_boost_pending",
    "total_house_paid",
);

fn reset_pool_state(today: String) -> HashMap<String, Any> {
    "リセット後の economy_pool.json の中身（全キーを明示する）。";
    let mut state: HashMap<String, Any> = HashMap::from([("pool", RESET_POOL)]);
    for key in _POOL_RESET_KEYS {
        state.insert(key, 0);
    }
    state.insert("last_release_date", today);
    state
}

fn clear_gambling_sessions(raw: Any) -> HashMap<String, Any> {
    "gambling.json から sessions と duels だけを空にする（他は保持）。";
    let mut state = if isinstance(raw, dict) {
        dict(raw)
    } else {
        HashMap::new()
    };
    state["sessions"] = HashMap::new();
    state["duels"] = HashMap::new();
    state
}

fn summarize_users(rows: Vec<HashMap<String, Any>>) -> HashMap<String, i64> {
    "users の行リストから件数と総残高を集計する。";
    HashMap::from([
        ("users", (rows.len() as i64)),
        (
            "total_balance",
            rows.iter()
                .map(|row| (*row.get(&"balance").cloned() || 0 as i64))
                .sum::<i64>(),
        ),
        (
            "total_debt",
            rows.iter()
                .map(|row| (*row.get(&"debt").cloned() || 0 as i64))
                .sum::<i64>(),
        ),
    ])
}

fn is_reset_state(rows: Vec<HashMap<String, Any>>, pool_raw: Any) -> bool {
    "既にリセット後の状態かどうか（二重実行ガード）。";
    if !isinstance(pool_raw, dict) {
        return false;
    }
    if (pool_raw.get("pool") || 0 as i64) != RESET_POOL {
        return false;
    }
    if _POOL_RESET_KEYS
        .iter()
        .any(|key| (pool_raw.get(*key) || 0 as i64) != 0)
    {
        return false;
    }
    rows.iter().all(|row| {
        (*row.get(&"balance").cloned() || 0 as i64) == RESET_BALANCE
            && (*row.get(&"debt").cloned() || 0 as i64) == 0
    })
}

// UNIMPLEMENTED: class UsersIO: inheritance from Protocol is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:101:0)

struct DbApiUsersIO {
    _db: Any,
}

impl DbApiUsersIO {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:114:4)

    fn new(db: Any) -> Self {
        Self { _db }
    }

    fn fetch_all(&self) -> Vec<HashMap<String, Any>> {
        let mut rows: Vec<HashMap<String, Any>> = vec![];
        let mut offset = 0;
        while true {
            let mut response = self
                ._db
                .table("users")
                .select("user_id, balance, debt")
                .range(offset, offset + PAGE_SIZE - 1)
                .execute();
            let mut page = response.data || vec![];
            for row in page {
                rows.push(HashMap::from([
                    ("user_id", (row.get("user_id").to_string())),
                    ("balance", (row.get("balance") || 0 as i64)),
                    ("debt", (row.get("debt") || 0 as i64)),
                ]));
            }
            if (page.len() as i64) < PAGE_SIZE {
                return rows;
            }
            offset += PAGE_SIZE;
        }
    }

    fn set_balance(&self, user_id: String, balance: i64, debt: i64) {
        self._db
            .table("users")
            .update(HashMap::from([
                ("balance", (balance as i64)),
                ("debt", (debt as i64)),
            ]))
            .eq("user_id", user_id)
            .execute();
    }
}

fn build_users_io() -> UsersIO {
    // UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:144:4)
    DbApiUsersIO::new(config.db_api)
}

fn _read_json(path: Path) -> Any {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:154:4)
    return serde_json::from_str::<serde_json::Value>(&path.read_text()).unwrap();
}

fn _write_json(path: Path, payload: Any) {
    path.parent.mkdir();
    let mut tmp = path.with_suffix(format!("{}{}", path.suffix, ".tmp"));
    tmp.write_text(serde_json::to_string(&payload).unwrap());
    tmp.replace(path);
}

fn describe_current(users_io: UsersIO, data_dir: Path) -> HashMap<String, Any> {
    "現在の状態の要約（読み取りのみ）。";
    let mut rows = users_io.fetch_all();
    let mut pool_raw = _read_json(data_dir / "economy_pool.json");
    let mut summary: HashMap<String, Any> = HashMap::from([("rows", rows)]);
    summary.insert(
        "pool",
        if isinstance(pool_raw, dict) {
            (pool_raw.get("pool") || 0 as i64)
        } else {
            ()
        },
    );
    summary.insert(
        "treasury",
        if isinstance(pool_raw, dict) {
            (pool_raw.get("treasury") || 0 as i64)
        } else {
            ()
        },
    );
    summary.insert("already_reset", is_reset_state(rows, pool_raw));
    summary
}

// UNIMPLEMENTED: function apply_reset: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:184:0)

fn restore_backup(users_io: UsersIO, data_dir: Path, backup_dir: Path) -> HashMap<String, Any> {
    "バックアップから users と JSON 群を復元し、復元後サマリを返す。";
    let mut rows = _read_json(backup_dir / "users.json");
    if !isinstance(rows, list) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:232:8)
        panic!("raise");
    }
    for row in rows {
        users_io.set_balance(
            (row["user_id"].to_string()),
            (row.get("balance") || 0 as i64),
            (row.get("debt") || 0 as i64),
        );
    }
    for name in ("economy_pool.json", "gambling.json") {
        let mut source = backup_dir / name;
        if source.exists() {
            let mut target = data_dir / name;
            target.parent.mkdir();
            target.write_bytes(source.read_bytes());
        }
    }
    let mut after = users_io.fetch_all();
    let mut pool_raw = _read_json(data_dir / "economy_pool.json");
    HashMap::from([(
        "pool",
        if isinstance(pool_raw, dict) {
            (pool_raw.get("pool") || 0 as i64)
        } else {
            ()
        },
    )])
}

fn _print_summary(title: String, summary: HashMap<String, Any>) {
    println!("=== {} ===", title);
    println!("{}", unimplemented!());
    println!("{}", unimplemented!());
    if summary.get(&"pool").cloned() != () {
        println!("{}", unimplemented!());
    }
}

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut parser = argparse::ArgumentParser();
    parser.add_argument("--apply");
    parser.add_argument("--restore");
    parser.add_argument("--backup-dir");
    parser.add_argument("--data-dir");
    let mut args = parser.parse_args(argv);
    if args.apply && args.restore != () {
        parser.error("--apply と --restore は同時に指定できません");
    }
    let mut io = users_io || build_users_io();
    let mut data = data_dir || args.data_dir || ROOT / "data";
    if args.restore != () {
        let mut summary = restore_backup(io, data, args.restore);
        _print_summary("復元後の状態".to_string(), summary);
        return 0;
    }
    let mut current = describe_current(io, data);
    _print_summary("現在の状態".to_string(), current);
    if !args.apply {
        println!();
        println!("{}", unimplemented!());
        return 0;
    }
    if current["already_reset"] {
        println!(
            "{}",
            "既にリセット後の状態です（冪等ガード）。何も書きませんでした。"
        );
        return 0;
    }
    let mut backup_dir = args.backup_dir
        || Path.home()
            / "BOT-backups"
            / format!(
                "economy-reset-{}",
                datetime::now().strftime("%Y%m%d-%H%M%S")
            );
    let mut result = apply_reset(io, data, backup_dir);
    println!();
    println!("バックアップ: {}", result["backup_dir"]);
    _print_summary("リセット後の状態".to_string(), result);
    let mut expected = result["users"] * RESET_BALANCE;
    if result["total_balance"] != expected {
        println!("{}", unimplemented!());
        return 1;
    }
    return 0;
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/economy_reset.py:315:4)
    panic!("raise");
}
