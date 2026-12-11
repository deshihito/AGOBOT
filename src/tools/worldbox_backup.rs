//! AGO WORLD BOX のワールド差分バックアップ / 復旧ツール（バッチ9b）。
//!
//! bot_kv の worldbox_* 名前空間を丸ごと JSON ファイルへ書き出し（dump）、
//! ファイルから戻す（restore）。Pi 上で Bot を止めた状態で実行する想定。
//!
//! 使い方:
//!     python tools/worldbox_backup.py dump --out backup.json
//!     python tools/worldbox_backup.py restore --in backup.json [--yes]
//!
//! restore は対象名前空間の既存キーを消してから書き戻す（完全復元）。
//! --yes が無い場合は対象と件数だけを表示して終わる（ドライラン）。

use std::path::PathBuf;

fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/worldbox_backup.py:16:0)

// import asyncio (mapped)

// import json (mapped)

// import sys (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tools/worldbox_backup.py:24:0)

pub const NAMESPACES: &[&str] = &[
    "worldbox_arena",
    "worldbox_auth",
    "worldbox_board",
    "worldbox_casino",
    "worldbox_casino_tournament",
    "worldbox_chat",
    "worldbox_chat_outbox",
    "worldbox_containers",
    "worldbox_deaths",
    "worldbox_discord_directory",
    "worldbox_economy",
    "worldbox_economy_applied",
    "worldbox_fishing",
    "worldbox_ground_items",
    "worldbox_guild_shop",
    "worldbox_instances",
    "worldbox_machines",
    "worldbox_market",
    "worldbox_metrics",
    "worldbox_metrics_econ",
    "worldbox_metrics_users",
    "worldbox_mobs",
    "worldbox_nation_settings",
    "worldbox_nations",
    "worldbox_objects",
    "worldbox_ops",
    "worldbox_party",
    "worldbox_presence",
    "worldbox_profiles",
    "worldbox_pvp",
    "worldbox_racing",
    "worldbox_requests",
    "worldbox_rest",
    "worldbox_save",
    "worldbox_stalls",
    "worldbox_tile_journal",
    "worldbox_tiles",
    "worldbox_tournament",
    "worldbox_trade",
    "worldbox_union_board",
    "worldbox_union_goals",
    "worldbox_union_settings",
    "worldbox_warp",
    "worldbox_wars",
];

// UNIMPLEMENTED: function dump_all: return type annotation has no Rust equivalent in v1 (tools/worldbox_backup.py:75:0)

// UNIMPLEMENTED: function `restore_all` has unannotated parameter(s): data (tools/worldbox_backup.py:84:0)

pub fn main() {
    {
        let _ = 0;
        let _ = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .to_string_lossy()
            .into_owned();
    };
    let mut parser = argparse.ArgumentParser();
    let mut sub = parser.add_subparsers();
    let mut p_dump = sub.add_parser("dump");
    p_dump.add_argument("--out");
    let mut p_restore = sub.add_parser("restore");
    p_restore.add_argument("--in");
    p_restore.add_argument("--yes");
    let mut args = parser.parse_args();
    if args.cmd == "dump" {
        let mut data = __xlate_block_on(dump_all());
        std::fs::write(
            &std::path::PathBuf::from(args.out),
            &serde_json::to_string(&data).unwrap(),
        )
        .unwrap();
        let mut total = data
            .values()
            .into_iter()
            .map(|v| ((v).len() as i64))
            .sum::<i64>();
        println!(
            "dump: {} namespaces, {} keys -> {}",
            ((data).len() as i64),
            total,
            args.out
        );
    } else {
        let mut data = serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(&std::path::PathBuf::from(args.infile)).unwrap(),
        )
        .unwrap();
        let mut counts = __xlate_block_on(restore_all(data, args.yes));
        let mut total = counts.values().into_iter().sum::<i64>();
        let mut mode = if args.yes { "restore" } else { "dry-run" };
        println!(
            "{}: {} namespaces, {} keys",
            mode,
            ((counts).len() as i64),
            total
        );
    }
}
