//! SQLite store for the Web app: users, sessions, GitHub connections,
//! projects and jobs. Standard library only.
//!
//! Note: GitHub access tokens are stored in this file. The file is created
//! with 0600 permissions and must be treated as a secret by the operator.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/store.py:7:0)

// UNIMPLEMENTED: import secrets (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/store.py:10:0)

// UNIMPLEMENTED: import sqlite3 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/store.py:11:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/store.py:12:0)

const SCHEMA: &str = "\nCREATE TABLE IF NOT EXISTS users (\n    id INTEGER PRIMARY KEY,\n    discord_id TEXT UNIQUE NOT NULL,\n    username TEXT NOT NULL,\n    avatar TEXT,\n    created_at INTEGER NOT NULL\n);\nCREATE TABLE IF NOT EXISTS sessions (\n    token TEXT PRIMARY KEY,\n    user_id INTEGER NOT NULL,\n    expires_at INTEGER NOT NULL\n);\nCREATE TABLE IF NOT EXISTS github_connections (\n    user_id INTEGER PRIMARY KEY,\n    access_token TEXT NOT NULL,\n    github_login TEXT,\n    connected_at INTEGER NOT NULL\n);\nCREATE TABLE IF NOT EXISTS projects (\n    id TEXT PRIMARY KEY,\n    user_id INTEGER NOT NULL,\n    name TEXT NOT NULL,\n    source TEXT NOT NULL,\n    github_full_name TEXT,\n    workspace TEXT NOT NULL,\n    created_at INTEGER NOT NULL\n);\nCREATE TABLE IF NOT EXISTS jobs (\n    id TEXT PRIMARY KEY,\n    user_id INTEGER NOT NULL,\n    project_id TEXT NOT NULL,\n    task TEXT NOT NULL,\n    profile TEXT NOT NULL,\n    mode TEXT NOT NULL,\n    status TEXT NOT NULL,\n    branch TEXT,\n    run_dir TEXT,\n    diff_stat TEXT,\n    final_text TEXT,\n    pr_url TEXT,\n    error TEXT,\n    created_at INTEGER NOT NULL,\n    updated_at INTEGER NOT NULL\n);\n";

// UNIMPLEMENTED: class Store: field `db_path` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/store.py:63:0)

fn main() {}
