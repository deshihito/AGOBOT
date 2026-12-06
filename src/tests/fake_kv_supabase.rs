//! core/support/storage.py のテスト用の、bot_kv テーブルだけを持つ偽の Supabase クライアント。

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/tests/fake_kv_supabase.py:3:0)

// UNIMPLEMENTED: class APIError: inheritance from Exception is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/fake_kv_supabase.py:6:0)

// UNIMPLEMENTED: class _Result: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/fake_kv_supabase.py:12:0)

// UNIMPLEMENTED: class _Query: field `contains_filters` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/fake_kv_supabase.py:17:0)

// UNIMPLEMENTED: class FakeKVSupabase: field `rows` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/fake_kv_supabase.py:86:0)

fn missing_table_error() -> APIError {
    APIError::new("Could not find the table 'public.bot_kv' in the schema cache")
}

fn main() {}
