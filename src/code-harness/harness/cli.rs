//! CLI entry point for AGO CODE HARNESS.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:2:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:4:0)

// UNIMPLEMENTED: import agent (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:9:0)

// UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:10:0)

// UNIMPLEMENTED: import deepai (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:11:0)

// UNIMPLEMENTED: function _cmd_models: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:14:0)

// UNIMPLEMENTED: function _cmd_run: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:27:0)

// UNIMPLEMENTED: function _cmd_sessions: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:64:0)

// UNIMPLEMENTED: function _cmd_config: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:79:0)

// UNIMPLEMENTED: function _cmd_ui: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:90:0)

// UNIMPLEMENTED: function _cmd_web: parameter `args` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:97:0)

fn main() {
    let mut parser = argparse::ArgumentParser();
    parser.add_argument("--config");
    let mut sub = parser.add_subparsers();
    let mut p_run = sub.add_parser("run");
    p_run.add_argument("--config");
    p_run.add_argument("task");
    p_run.add_argument("--dir");
    p_run.add_argument("--profile");
    p_run.add_argument("--model");
    p_run.add_argument("--mode");
    p_run.add_argument("--max-steps");
    p_run.add_argument("--no-branch");
    p_run.add_argument("--session");
    p_run.add_argument("--resume");
    p_run.set_defaults();
    let mut p_models = sub.add_parser("models");
    p_models.set_defaults();
    let mut p_sessions = sub.add_parser("sessions");
    p_sessions.add_argument("--config");
    p_sessions.add_argument("--dir");
    p_sessions.set_defaults();
    let mut p_config = sub.add_parser("config");
    p_config.add_argument("--config");
    p_config.add_argument("config_cmd");
    p_config.set_defaults();
    let mut p_ui = sub.add_parser("ui");
    p_ui.add_argument("--config");
    p_ui.add_argument("--dir");
    p_ui.add_argument("--port");
    p_ui.set_defaults();
    let mut p_web = sub.add_parser("web");
    p_web.add_argument("--port");
    p_web.set_defaults();
    let mut args = parser.parse_args(argv);
    if getattr(args, "config_sub", ()) {
        args.config = args.config_sub;
    }
    return args.func(args);
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/cli.py:153:4)
    panic!("raise");
}
