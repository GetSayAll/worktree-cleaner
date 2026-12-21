//! Argument parsing and command dispatch for `wtc`.

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use clap::error::ErrorKind;
use clap::{Args, Parser, Subcommand};
use serde::Serialize;
use serde_json::Value;
use worktree_core::cleanup::{execute_plan, ExecuteOptions, ExecutionOutcome};
use worktree_core::path::expand_tilde;
use worktree_core::{
    discover_workspace, scan_project, CleanupPlan, DetailCode, ExecutionResult, HistoryAction,
    HygieneLevel, ProjectSnapshot, SafetyStatus, ScanError, ScanOptions, WorkspaceSnapshot,
    SNAPSHOT_SCHEMA_VERSION,
};

use crate::plan::{build_plan, plan_requires_acknowledgement, Selection};
use crate::{
    EXIT_FAILURE, EXIT_NOT_FOUND, EXIT_NOT_REPOSITORY, EXIT_OK, EXIT_PERMISSION_DENIED, EXIT_USAGE,
    SKILL_MARKDOWN,
};

const EXIT_CODE_HELP: &str = "\
Exit codes:
  0  success
  1  operation failed (I/O, parse error, a cleanup item failed, or the audit log could not be written)
  2  invalid arguments, or refused by a safety check (blockers, missing --acknowledge, invalid selection)
  3  path or file not found
  4  not a Git repository
  5  permission denied";

/// Worktree Cleaner CLI: audit and safely clean Git worktrees and build
/// artifacts. Scanning is read-only; execution runs only from a reviewed plan
/// and re-checks every item before touching it.
#[derive(Debug, Parser)]
#[command(
    name = "wtc",
    version,
    about = "Audit and safely clean Git worktrees and build artifacts",
    long_about = None,
    after_help = EXIT_CODE_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Scan one repository (read-only) and report worktrees, artifacts, and hygiene.
    Scan(ScanArgs),
    /// Build a cleanup plan from a snapshot JSON file.
    Plan(PlanArgs),
    /// Execute a cleanup plan after re-checking every item against its snapshot.
    Clean(CleanArgs),
    /// Discover Git repositories below a folder without scanning them.
    Workspace(WorkspaceArgs),
    /// Print the agent skill document to stdout.
    Skill,
}

#[derive(Debug, Args)]
struct ScanArgs {
    /// Repository path to scan.
    #[arg(value_name = "PATH")]
    path: PathBuf,
    /// Print the ProjectSnapshot JSON to stdout.
    #[arg(long)]
    json: bool,
    /// Also write the ProjectSnapshot JSON to this file. Keep it outside the
    /// repository if the working tree must stay untouched.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Maximum depth below a worktree root for artifact candidates.
    #[arg(long, default_value_t = 6, value_name = "N")]
    max_depth: usize,
    /// Budget for one directory size measurement.
    #[arg(long, default_value_t = 300_000, value_name = "MS")]
    per_dir_timeout_ms: u64,
    /// Budget for the whole scan.
    #[arg(long, default_value_t = 600_000, value_name = "MS")]
    scan_budget_ms: u64,
    /// Activity window in days.
    #[arg(long, default_value_t = worktree_core::DEFAULT_ACTIVITY_DAYS, value_name = "DAYS")]
    activity_days: u32,
    /// Treat untracked files as Unsafe instead of Review.
    #[arg(long)]
    untracked_unsafe: bool,
    /// Whitelist rule; repeat to add more.
    #[arg(long, value_name = "PATH")]
    whitelist: Vec<String>,
    /// Budget for one Git operation.
    #[arg(long, default_value_t = 10_000, value_name = "MS")]
    git_timeout_ms: u64,
}

#[derive(Debug, Args)]
struct PlanArgs {
    /// Snapshot JSON produced by `wtc scan`.
    #[arg(value_name = "SNAPSHOT")]
    snapshot: PathBuf,
    /// Select exactly this worktree or artifact path instead of every Safe item.
    #[arg(long = "select", value_name = "PATH")]
    select: Vec<String>,
    /// Minimum artifact size for the default selection, in megabytes.
    #[arg(long, default_value_t = 10, value_name = "MB")]
    min_artifact_mb: u64,
    /// Whitelist rule; repeat to add more.
    #[arg(long, value_name = "PATH")]
    whitelist: Vec<String>,
    /// Print the CleanupPlan JSON to stdout.
    #[arg(long)]
    json: bool,
    /// Also write the CleanupPlan JSON to this file.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct CleanArgs {
    /// CleanupPlan JSON to execute.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The ProjectSnapshot JSON the plan was built from.
    #[arg(long, value_name = "FILE")]
    snapshot: PathBuf,
    /// Confirm high-risk items (untracked files, five or more items, 10 GB, or an unknown size).
    #[arg(long)]
    acknowledge: bool,
    /// Activity window in days used by the re-check.
    #[arg(long, default_value_t = worktree_core::DEFAULT_ACTIVITY_DAYS, value_name = "DAYS")]
    activity_days: u32,
    /// Treat untracked files as Unsafe during the re-check.
    #[arg(long)]
    untracked_unsafe: bool,
    /// Whitelist rule; repeat to add more.
    #[arg(long, value_name = "PATH")]
    whitelist: Vec<String>,
    /// Budget for one size measurement during the re-check.
    #[arg(long, default_value_t = 300_000, value_name = "MS")]
    per_dir_timeout_ms: u64,
    /// Budget for one Git operation during the re-check.
    #[arg(long, default_value_t = 10_000, value_name = "MS")]
    git_timeout_ms: u64,
    /// Write the audit log here instead of the default local log path.
    #[arg(long, value_name = "FILE")]
    log: Option<PathBuf>,
    /// Print the ExecutionOutcome JSON to stdout.
    #[arg(long)]
    json: bool,
    /// Also write the ExecutionOutcome JSON to this file.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct WorkspaceArgs {
    /// Folder to search for Git repositories.
    #[arg(value_name = "PATH")]
    path: PathBuf,
    /// Print the WorkspaceSnapshot JSON to stdout.
    #[arg(long)]
    json: bool,
    /// Also write the WorkspaceSnapshot JSON to this file.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

/// Parses arguments and runs one command, writing to the supplied streams.
pub fn execute<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            return match error.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(out, "{error}");
                    EXIT_OK
                }
                _ => {
                    let _ = write!(err, "{error}");
                    EXIT_USAGE
                }
            };
        }
    };

    match cli.command {
        Command::Scan(args) => run_scan(args, out, err),
        Command::Plan(args) => run_plan(args, out, err),
        Command::Clean(args) => run_clean(args, out, err),
        Command::Workspace(args) => run_workspace(&args, out, err),
        Command::Skill => {
            let _ = out.write_all(SKILL_MARKDOWN.as_bytes());
            EXIT_OK
        }
    }
}

fn run_scan(args: ScanArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let requested = match preflight_directory(&args.path, err) {
        Ok(path) => path,
        Err(code) => return code,
    };
    let options = ScanOptions {
        max_depth: args.max_depth.max(1),
        per_dir_timeout_ms: args.per_dir_timeout_ms.max(1),
        scan_budget_ms: args.scan_budget_ms,
        recent_activity_days: args.activity_days,
        untracked_as_unsafe: args.untracked_unsafe,
        whitelist: args.whitelist,
        git_timeout_ms: args.git_timeout_ms.max(1),
    };
    let snapshot = match scan_project(&requested, &options) {
        Ok(snapshot) => snapshot,
        Err(error) => return report_scan_error(error, &requested, err),
    };
    match emit(
        &snapshot,
        args.output.as_deref(),
        args.json,
        out,
        err,
        |writer| human_snapshot(&snapshot, writer),
    ) {
        Ok(()) => EXIT_OK,
        Err(code) => code,
    }
}

fn run_plan(args: PlanArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let snapshot_label = args.snapshot.display().to_string();
    let text = match read_input(&args.snapshot, "snapshot", err) {
        Ok(text) => text,
        Err(code) => return code,
    };
    let snapshot = match parse_snapshot(&text, &snapshot_label, err) {
        Ok(snapshot) => snapshot,
        Err(code) => return code,
    };
    let min_bytes = args.min_artifact_mb.saturating_mul(1024 * 1024);
    let selection = if args.select.is_empty() {
        Selection::DefaultSafe
    } else {
        Selection::Explicit(args.select)
    };
    let plan = match build_plan(&snapshot, &selection, min_bytes, &args.whitelist) {
        Ok(plan) => plan,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return EXIT_USAGE;
        }
    };
    match emit(
        &plan,
        args.output.as_deref(),
        args.json,
        out,
        err,
        |writer| human_plan(&plan, writer),
    ) {
        Ok(()) => EXIT_OK,
        Err(code) => code,
    }
}

fn run_clean(args: CleanArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let snapshot_label = args.snapshot.display().to_string();
    let snapshot_text = match read_input(&args.snapshot, "snapshot", err) {
        Ok(text) => text,
        Err(code) => return code,
    };
    let snapshot = match parse_snapshot(&snapshot_text, &snapshot_label, err) {
        Ok(snapshot) => snapshot,
        Err(code) => return code,
    };

    let plan_label = args.plan.display().to_string();
    let plan_text = match read_input(&args.plan, "plan", err) {
        Ok(text) => text,
        Err(code) => return code,
    };
    let plan: CleanupPlan = match serde_json::from_str(&plan_text) {
        Ok(plan) => plan,
        Err(error) => {
            let _ = writeln!(
                err,
                "error: {plan_label} is not a valid CleanupPlan: {error}"
            );
            return EXIT_FAILURE;
        }
    };

    if !plan.blockers.is_empty() {
        let _ = writeln!(
            err,
            "error: the plan has blockers and cannot run; resolve them or build a new plan:"
        );
        for blocker in &plan.blockers {
            let _ = writeln!(err, "  - {blocker}");
        }
        return EXIT_USAGE;
    }
    if plan.worktree_removals.is_empty() && plan.trash_moves.is_empty() {
        let _ = writeln!(err, "error: the plan has no items to execute");
        return EXIT_USAGE;
    }

    let acknowledgement = plan_requires_acknowledgement(&plan, &snapshot);
    if !acknowledgement.is_empty() && !args.acknowledge {
        let _ = writeln!(
            err,
            "error: this plan requires explicit acknowledgement; review these reasons and re-run with --acknowledge:"
        );
        for reason in &acknowledgement {
            let _ = writeln!(err, "  - {reason}");
        }
        return EXIT_USAGE;
    }

    let options = ExecuteOptions {
        recent_activity_days: args.activity_days,
        untracked_as_unsafe: args.untracked_unsafe,
        whitelist: args.whitelist,
        per_dir_timeout: Duration::from_millis(args.per_dir_timeout_ms.max(1)),
        git_timeout: Duration::from_millis(args.git_timeout_ms.max(1)),
        now: SystemTime::now(),
        log_path: args.log.or_else(worktree_core::log::default_log_path),
    };
    let outcome = execute_plan(&plan, &snapshot, &options);
    if let Some(log_error) = &outcome.log_error {
        let _ = writeln!(
            err,
            "warning: the cleanup ran, but the operation log could not be written: {log_error}"
        );
    }
    if let Err(code) = emit(
        &outcome,
        args.output.as_deref(),
        args.json,
        out,
        err,
        |writer| human_outcome(&outcome, writer),
    ) {
        return code;
    }
    if outcome.log_error.is_some()
        || outcome
            .entries
            .iter()
            .any(|entry| entry.result == ExecutionResult::Failed)
    {
        EXIT_FAILURE
    } else {
        EXIT_OK
    }
}

fn run_workspace(args: &WorkspaceArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let requested = match preflight_directory(&args.path, err) {
        Ok(path) => path,
        Err(code) => return code,
    };
    let snapshot = match discover_workspace(&requested) {
        Ok(snapshot) => snapshot,
        Err(error) => return report_scan_error(error, &requested, err),
    };
    match emit(
        &snapshot,
        args.output.as_deref(),
        args.json,
        out,
        err,
        |writer| human_workspace(&snapshot, writer),
    ) {
        Ok(()) => EXIT_OK,
        Err(code) => code,
    }
}

fn preflight_directory(path: &Path, err: &mut dyn Write) -> Result<String, i32> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        let _ = writeln!(err, "error: the path is empty");
        return Err(EXIT_USAGE);
    }
    match fs::metadata(expand_tilde(trimmed)) {
        Ok(metadata) if metadata.is_dir() => Ok(trimmed.to_string()),
        Ok(_) => {
            let _ = writeln!(err, "error: not a directory: {trimmed}");
            Err(EXIT_NOT_FOUND)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = writeln!(err, "error: the path does not exist: {trimmed}");
            Err(EXIT_NOT_FOUND)
        }
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let _ = writeln!(err, "error: permission denied: {trimmed}");
            Err(EXIT_PERMISSION_DENIED)
        }
        Err(error) => {
            let _ = writeln!(err, "error: cannot read {trimmed}: {error}");
            Err(EXIT_FAILURE)
        }
    }
}

fn report_scan_error(error: ScanError, requested: &str, err: &mut dyn Write) -> i32 {
    match error {
        ScanError::Empty => {
            let _ = writeln!(err, "error: the path is empty");
            EXIT_USAGE
        }
        ScanError::NotFound(path) => {
            let _ = writeln!(err, "error: the path does not exist: {path}");
            EXIT_NOT_FOUND
        }
        ScanError::NotAGitRepository(_) => {
            let _ = writeln!(err, "error: not a Git repository: {requested}");
            EXIT_NOT_REPOSITORY
        }
        ScanError::GitFailed(detail) => {
            if detail.to_lowercase().contains("permission denied")
                || detail.to_lowercase().contains("access denied")
            {
                let _ = writeln!(err, "error: permission denied: {requested}");
                EXIT_PERMISSION_DENIED
            } else {
                let _ = writeln!(err, "error: the repository could not be read: {detail}");
                EXIT_FAILURE
            }
        }
    }
}

fn read_input(path: &Path, label: &str, err: &mut dyn Write) -> Result<String, i32> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = writeln!(err, "error: {label} not found: {}", path.display());
            Err(EXIT_NOT_FOUND)
        }
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let _ = writeln!(err, "error: permission denied: {}", path.display());
            Err(EXIT_PERMISSION_DENIED)
        }
        Err(error) => {
            let _ = writeln!(err, "error: could not read {}: {error}", path.display());
            Err(EXIT_FAILURE)
        }
    }
}

fn parse_snapshot(text: &str, label: &str, err: &mut dyn Write) -> Result<ProjectSnapshot, i32> {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => {
            let _ = writeln!(err, "error: {label} is not valid JSON: {error}");
            return Err(EXIT_FAILURE);
        }
    };
    let Some(version) = value.get("schema_version").and_then(Value::as_u64) else {
        let _ = writeln!(err, "error: {label} has no numeric schema_version");
        return Err(EXIT_FAILURE);
    };
    let supported = u64::from(SNAPSHOT_SCHEMA_VERSION);
    if version > supported {
        let _ = writeln!(
            err,
            "error: {label} uses snapshot schema_version {version}, which is newer than this CLI supports ({supported}); upgrade Worktree Cleaner"
        );
        return Err(EXIT_FAILURE);
    }
    if version < supported {
        let _ = writeln!(
            err,
            "error: {label} uses snapshot schema_version {version}, which is older than this CLI supports ({supported}); scan the repository again with this CLI"
        );
        return Err(EXIT_FAILURE);
    }
    serde_json::from_value(value).map_err(|error| {
        let _ = writeln!(
            err,
            "error: {label} is not a valid ProjectSnapshot: {error}"
        );
        EXIT_FAILURE
    })
}

fn emit<T: Serialize>(
    value: &T,
    output: Option<&Path>,
    json_stdout: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
    human: impl FnOnce(&mut dyn Write),
) -> Result<(), i32> {
    let serialized = match serde_json::to_string_pretty(value) {
        Ok(mut text) => {
            text.push('\n');
            text
        }
        Err(error) => {
            let _ = writeln!(err, "error: could not serialize the result: {error}");
            return Err(EXIT_FAILURE);
        }
    };
    if let Some(path) = output {
        if let Err(error) = fs::write(path, &serialized) {
            let _ = writeln!(err, "error: could not write {}: {error}", path.display());
            return Err(EXIT_FAILURE);
        }
    }
    if json_stdout {
        let _ = out.write_all(serialized.as_bytes());
    } else {
        human(out);
    }
    Ok(())
}

fn human_snapshot(snapshot: &ProjectSnapshot, out: &mut dyn Write) {
    let _ = writeln!(out, "Repository: {}", snapshot.root);
    let _ = writeln!(
        out,
        "Default branch: {}",
        snapshot.default_branch.as_deref().unwrap_or("unknown")
    );
    let (safe, review, unsafe_count) =
        status_counts(&snapshot.worktrees, |record| record.safety.status);
    let _ = writeln!(
        out,
        "Worktrees: {} total (Safe {safe}, Review {review}, Unsafe {unsafe_count})",
        snapshot.worktrees.len()
    );
    let (safe, review, unsafe_count) =
        status_counts(&snapshot.artifacts, |record| record.safety.status);
    let _ = writeln!(
        out,
        "Artifacts: {} total (Safe {safe}, Review {review}, Unsafe {unsafe_count})",
        snapshot.artifacts.len()
    );
    let met = snapshot
        .hygiene
        .rules
        .iter()
        .filter(|rule| rule.level == HygieneLevel::Ok)
        .count();
    let broken = snapshot
        .hygiene
        .rules
        .iter()
        .filter(|rule| rule.level == HygieneLevel::Violation)
        .count();
    let _ = writeln!(
        out,
        "Hygiene: {met} of {} rules met, {broken} broken",
        snapshot.hygiene.rules.len()
    );
    if !snapshot.warnings.is_empty() {
        let _ = writeln!(out, "Warnings: {}", snapshot.warnings.len());
        for warning in &snapshot.warnings {
            let _ = writeln!(out, "  - {warning}");
        }
    }
}

fn status_counts<T>(records: &[T], status: impl Fn(&T) -> SafetyStatus) -> (usize, usize, usize) {
    let mut safe = 0;
    let mut review = 0;
    let mut unsafe_count = 0;
    for record in records {
        match status(record) {
            SafetyStatus::Safe => safe += 1,
            SafetyStatus::Review => review += 1,
            SafetyStatus::Unsafe => unsafe_count += 1,
        }
    }
    (safe, review, unsafe_count)
}

fn human_plan(plan: &CleanupPlan, out: &mut dyn Write) {
    let _ = writeln!(out, "Worktree removals ({}):", plan.worktree_removals.len());
    for item in &plan.worktree_removals {
        let branch = item.branch.as_deref().unwrap_or("(detached)");
        let force = if item.force { " [force]" } else { "" };
        let _ = writeln!(
            out,
            "  - {}{force} ({branch}) {}",
            item.path,
            format_bytes(item.size_bytes)
        );
        let _ = writeln!(out, "    {}", item.command);
        if !item.untracked_files.is_empty() {
            let _ = writeln!(
                out,
                "    untracked files: {}",
                item.untracked_files.join(", ")
            );
        }
    }
    let _ = writeln!(out, "Trash moves ({}):", plan.trash_moves.len());
    for item in &plan.trash_moves {
        let bundled = item
            .bundled_with_worktree
            .as_ref()
            .map_or_else(String::new, |owner| format!(" [bundled with {owner}]"));
        let _ = writeln!(
            out,
            "  - {} ({}, {}, {} files){bundled}",
            item.path,
            item.artifact_kind,
            format_bytes(item.size_bytes),
            item.file_count
        );
    }
    if plan.total_bytes_unknown > 0 {
        let _ = writeln!(
            out,
            "Total: ≥ {} ({} unknown {})",
            format_bytes(Some(plan.total_bytes)),
            plan.total_bytes_unknown,
            if plan.total_bytes_unknown == 1 {
                "size"
            } else {
                "sizes"
            }
        );
    } else {
        let _ = writeln!(out, "Total: {}", format_bytes(Some(plan.total_bytes)));
    }
    if !plan.blockers.is_empty() {
        let _ = writeln!(out, "Blockers ({}):", plan.blockers.len());
        for blocker in &plan.blockers {
            let _ = writeln!(out, "  - {blocker}");
        }
    }
    if !plan.ack_reasons.is_empty() {
        let _ = writeln!(
            out,
            "Acknowledgement required ({}) — pass --acknowledge after review:",
            plan.ack_reasons.len()
        );
        for reason in &plan.ack_reasons {
            let _ = writeln!(out, "  - {reason}");
        }
    }
}

fn human_outcome(outcome: &ExecutionOutcome, out: &mut dyn Write) {
    for entry in &outcome.entries {
        let result = match entry.result {
            ExecutionResult::Ok => "ok",
            ExecutionResult::Skipped => "skipped",
            ExecutionResult::Failed => "failed",
        };
        let action = action_name(entry.action);
        let code = detail_code_name(entry.detail_code).unwrap_or_default();
        let _ = writeln!(out, "[{result}] {action} {} {code}", entry.target);
    }
    let ok = outcome
        .entries
        .iter()
        .filter(|entry| entry.result == ExecutionResult::Ok)
        .count();
    let skipped = outcome
        .entries
        .iter()
        .filter(|entry| entry.result == ExecutionResult::Skipped)
        .count();
    let failed = outcome
        .entries
        .iter()
        .filter(|entry| entry.result == ExecutionResult::Failed)
        .count();
    let _ = writeln!(out, "Summary: {ok} ok, {skipped} skipped, {failed} failed");
}

fn human_workspace(snapshot: &WorkspaceSnapshot, out: &mut dyn Write) {
    let _ = writeln!(out, "Folder: {}", snapshot.root);
    let _ = writeln!(out, "Repositories: {}", snapshot.repositories.len());
    for repository in &snapshot.repositories {
        let count = repository.worktree_count.map_or_else(
            || "worktree count unknown".to_string(),
            |count| {
                if count == 1 {
                    "1 worktree".to_string()
                } else {
                    format!("{count} worktrees")
                }
            },
        );
        let _ = writeln!(out, "  - {} ({count})", repository.path);
    }
    if !snapshot.warnings.is_empty() {
        let _ = writeln!(out, "Warnings: {}", snapshot.warnings.len());
        for warning in &snapshot.warnings {
            let _ = writeln!(out, "  - {warning}");
        }
    }
}

const fn action_name(action: HistoryAction) -> &'static str {
    match action {
        HistoryAction::WorktreeRemove => "worktree-remove",
        HistoryAction::TrashMove => "trash-move",
        HistoryAction::Prune => "prune",
        HistoryAction::CloneRetire => "clone-retire",
        HistoryAction::SimulatorDelete => "simulator-delete",
        HistoryAction::DockerRemove => "docker-remove",
    }
}

fn detail_code_name(code: Option<DetailCode>) -> Option<String> {
    let code = code?;
    serde_json::to_value(code)
        .ok()
        .and_then(|value| value.as_str().map(ToOwned::to_owned))
}

fn format_bytes(bytes: Option<u64>) -> String {
    match bytes {
        None => "unknown".to_string(),
        Some(value) if value < 1024 => format!("{value} B"),
        Some(value) => {
            const UNITS: [(&str, u64); 4] = [
                ("KB", 1 << 10),
                ("MB", 1 << 20),
                ("GB", 1 << 30),
                ("TB", 1 << 40),
            ];
            let mut unit = 0;
            while unit < UNITS.len() - 1 && value >= UNITS[unit].1 * 1024 {
                unit += 1;
            }
            let divisor = UNITS[unit].1;
            let whole = value / divisor;
            let hundredths = ((value % divisor) * 100) / divisor;
            if whole >= 100 {
                format!("{whole} {}", UNITS[unit].0)
            } else if whole >= 10 {
                format!("{whole}.{} {}", hundredths / 10, UNITS[unit].0)
            } else {
                format!("{whole}.{hundredths:02} {}", UNITS[unit].0)
            }
        }
    }
}
