//! Configuration for AGO CODE HARNESS.
//!
//! One JSON file (default: ./ago-harness.config.json, overridable with
//! AGO_HARNESS_CONFIG or --config) shared by the CLI and the Web UI.
//! Agents and subagents are configured as profiles: model, limits, allowed
//! tools and an extra system prompt.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:8:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:12:0)

const ALL_TOOLS: &[&str] = &[
    "list_files",
    "read_file",
    "write_file",
    "edit_file",
    "search_code",
    "run_command",
    "web_search",
    "web_fetch",
    "push_changes",
    "create_pull_request",
];

const READONLY_TOOLS: &[&str] = &[
    "list_files",
    "read_file",
    "search_code",
    "web_search",
    "web_fetch",
];

const REVIEW_PROTOCOL: &str = "Structured review protocol:\n- The harness already measured the project map (file tree, sizes, entry points, test commands) — it is in the system prompt. Trust it. Do NOT spend steps re-listing the project; orientation is at most 1/3 of your step budget.\n- Then pick the highest-risk code — entry points, the largest files, state and data handling, anything touching money, auth or external input — and READ it properly, in ranges. Skimming everything shallowly is a failed review.\n- Your final message is findings only, in this shape:\n  1. Findings, most severe first. Each one: [critical|major|minor] path:line — what is wrong, the evidence you actually read, and the impact.\n  2. \"Checked, no issues found\": the areas you genuinely read and cleared.\n  3. \"Not checked\": everything you did not reach. Say so plainly.\n- Never narrate process (\"I looked at X\") without a finding attached. Never report step counts or your own tool usage. Never state facts about a file you did not actually read.\n- If you run out of steps, the same format applies to what you have: partial findings beat a tour of the project.";

const _OLD_REVIEWER_EXTRA: &str =
    "Review only. Do not edit files. Point out defects with file and line references.";

struct AgentProfile {}

impl AgentProfile {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:38:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:39:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:40:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:41:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:42:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:43:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:44:4)

    // UNIMPLEMENTED: decorator @classmethod (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:47:4)
    // UNIMPLEMENTED: function from_dict: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:47:4)
}

struct GlobalSettings {}

impl GlobalSettings {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:54:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:55:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:56:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:57:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:58:4)
}

struct HarnessConfig {}

impl HarnessConfig {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:63:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:65:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:66:4)

    // UNIMPLEMENTED: decorator @classmethod (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:69:4)
    // UNIMPLEMENTED: function defaults: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:69:4)

    // UNIMPLEMENTED: decorator @classmethod (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:88:4)
    // UNIMPLEMENTED: function from_dict: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:88:4)

    // UNIMPLEMENTED: function to_dict: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:111:4)

    fn profile(&self, name: String) -> Option<AgentProfile> {
        if name == self.main.name {
            return Some(self.main);
        }
        for s in self.subagents {
            if s.name == name {
                return Some(s);
            }
        }
        None
    }
}

fn config_path(explicit: Option<String>) -> Path {
    if explicit {
        return std::path::PathBuf::from(explicit);
    }
    let mut env = os.environ.get("AGO_HARNESS_CONFIG");
    if env {
        return std::path::PathBuf::from(env);
    }
    Path.cwd() / "ago-harness.config.json"
}

fn load_config(explicit: Option<String>) -> (HarnessConfig, Path) {
    let mut path = config_path(explicit);
    if path.exists() {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/config.py:137:8)
        return (
            HarnessConfig
                .from_dict(serde_json::from_str::<serde_json::Value>(&path.read_text()).unwrap()),
            path,
        );
    }
    (HarnessConfig.defaults(), path)
}

fn save_config(cfg: HarnessConfig, explicit: Option<String>) -> Path {
    let mut path = config_path(explicit);
    path.write_text(serde_json::to_string(&cfg.to_dict()).unwrap());
    path
}

fn main() {
    let mut REVIEWER_EXTRA = format!("{}{}", "Review only. Do not edit files.\n", REVIEW_PROTOCOL);
}
