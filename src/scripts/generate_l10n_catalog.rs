//! Extract Japanese string literals and translate them into an English catalog.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/scripts/generate_l10n_catalog.py:3:0)

// UNIMPLEMENTED: import ast (/home/hatch/workspace/BOT-xlate-src/scripts/generate_l10n_catalog.py:4:0)

fn main() {
    let mut ROOT = pathlib.Path(__file__).resolve().parents[1];
    let mut OUT = ROOT / "core" / "locales" / "ja_to_en_source.json";
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/scripts/generate_l10n_catalog.py:9:0)
    for folder in (ROOT / "cogs", ROOT / "core") {
        for path in folder.rglob("*.py") {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/scripts/generate_l10n_catalog.py:12:8)
            let mut tree = ast::parse(path.read_text());
            for node in ast::walk(tree) {
                if !isinstance(node, ast.Constant) || !isinstance(node.value, str) {
                    continue;
                }
                let mut value = node.value;
                if !regex::Regex::new("[ぁ-んァ-ン一-龥]")
                    .unwrap()
                    .is_match(value)
                    || !value.strip()
                {
                    continue;
                }
                if (value.len() as i64) > 500
                    || value.startswith((
                        "http://", "https://", "SELECT ", "INSERT ", "UPDATE ", "CREATE ", "ALTER ",
                    ))
                {
                    continue;
                }
                let mut entry = values.setdefault(
                    value,
                    HashMap::from([("text", value), ("locations", vec![])]),
                );
                let mut locations = entry["locations"];
                // UNIMPLEMENTED: statement Assert is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/generate_l10n_catalog.py:26:12)
                if (locations.len() as i64) < 5 {
                    locations.push(format!("{}:{}", path.relative_to(ROOT), node.lineno));
                }
            }
        }
    }
    OUT.parent.mkdir();
    OUT.write_text(serde_json::to_string(&list(values.values())).unwrap() + "\n");
    println!("wrote {} source strings to {}", (values.len() as i64), OUT);
}
