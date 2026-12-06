//! AGOBOT Web のビルド状態を JSON に書き出す（deploy-web.sh から呼ばれる）。
//!
//! 実行中の Web サーバー（旧リリース）がこのファイルを読み、ビルド中の PR 番号を
//! 全ページ共通バナーと /status に表示する。書き込みは一時ファイル + rename で
//! 原子的に行い、読み手が書きかけの JSON を掴まないようにする。
//!
//! 使い方:
//!   write_build_status.py --path /srv/supabase-data/agobot-web/build-status.json       --repo ~/BOT --state building [--head <sha>] [--base <sha>]
//!
//! --base..--head のコミット件名・本文から PR 番号を集める。GitHub のマージ
//! コミットは件名が "Merge pull request #123 from ..." で PR タイトルが本文に
//! 入るため、タイトルは本文の先頭行を優先する。スカッシュマージ "(#123)" 形式
//! では件名自体がタイトルになる。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:17:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:19:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:23:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:25:0)

// UNIMPLEMENTED: function _git: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:31:0)

// UNIMPLEMENTED: function collect_prs: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:43:0)

fn main() {
    let mut PR_RE = re::compile("#(\\d+)");
    let mut MERGE_SUBJECT_RE = re::compile("^Merge pull request #\\d+ from \\S+\\s*$");
    let mut parser = argparse::ArgumentParser();
    parser.add_argument("--path");
    parser.add_argument("--repo");
    parser.add_argument("--state");
    parser.add_argument("--head");
    parser.add_argument("--base");
    let mut args = parser.parse_args();
    let mut head = args.head;
    if !head {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:94:8)
        head = _git(args.repo, "rev-parse", "HEAD").trim().to_string();
    }
    let mut base = args.base;
    if base && base == head {
        base = "";
    }
    let mut now = datetime::now(timezone.utc).isoformat();
    let mut started_at = now;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:106:4)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/deploy/write_build_status.py:107:4)
    let mut fh = open(args.path);
    let mut existing = json::load(fh);
    if existing.get("commit") == head && isinstance(existing.get("started_at"), str) {
        started_at = existing["started_at"];
    }
    let mut prs = if head {
        collect_prs(args.repo, head, base.to_string())
    } else {
        vec![]
    };
    if !prs && isinstance(existing.get("prs"), list) && existing.get("commit") == head {
        prs = existing["prs"];
    }
    let mut payload = HashMap::from([
        ("state", args.state),
        ("commit", head),
        ("prs", prs),
        ("started_at", started_at),
        (
            "finished_at",
            if args.state == "building" { () } else { now },
        ),
        ("updated_at", now),
    ]);
    os::makedirs(os.path.dirname(args.path));
    let mut tmp = format!("{}.tmp{}", args.path, os::getpid());
    let mut fh = open(tmp, "w");
    json::dump(payload, fh);
    fh.write("\n");
    os::replace(tmp, args.path);
    return 0;
    sys::exit(main());
}
