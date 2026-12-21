//! Worktree Cleaner CLI.
//!
//! The command-line adapter over `worktree-core`: read-only scans, plan
//! construction, and plan execution with the same safety rules as the desktop
//! app. No decisions live here; the verdicts and the executor come from the
//! core.

pub mod cli;
pub mod install;
pub mod plan;

/// The exit code conventions documented in the CLI help and the README.
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILURE: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 3;
pub const EXIT_NOT_REPOSITORY: i32 = 4;
pub const EXIT_PERMISSION_DENIED: i32 = 5;

/// The agent skill shipped with the repository and copied by the desktop app.
pub const SKILL_MARKDOWN: &str = include_str!("../../../skills/worktree-cleaner/SKILL.md");

/// Runs the CLI against the process arguments and returns its exit code.
pub fn run() -> i32 {
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let code = cli::execute(std::env::args_os(), &mut out, &mut err);
    let _ = std::io::Write::flush(&mut out);
    let _ = std::io::Write::flush(&mut err);
    code
}
