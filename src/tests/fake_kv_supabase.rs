//! core/support/storage.py のテスト用の、bot_kv テーブルだけを持つ偽の Supabase クライアント。

// import threading (mapped)

#[derive(Clone, Debug)]
pub struct APIError {
    pub message: String,
}
impl APIError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for APIError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class _Result: field `data` has no usable type annotation (from the __init__ parameter) (tests/fake_kv_supabase.py:12:0)

// UNIMPLEMENTED: class _Query: field `contains_filters` has no usable type annotation (from the __init__ parameter) (tests/fake_kv_supabase.py:17:0)

// UNIMPLEMENTED: class FakeKVSupabase: field `rows` has no usable type annotation (from the __init__ parameter) (tests/fake_kv_supabase.py:86:0)

pub fn missing_table_error() -> APIError {
    APIError::new(
        "Could not find the table 'public.bot_kv' in the schema cache",
        "PGRST205",
    )
}

fn main() {}
