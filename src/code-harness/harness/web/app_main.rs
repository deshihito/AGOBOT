//! Standalone entry: python -m harness.web.app_main [port]

// UNIMPLEMENTED: import app (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/app_main.py:4:0)

fn main() {
    serve(if (sys.argv.len() as i64) > 1 {
        (sys.argv[1] as i64)
    } else {
        8765
    });
}
