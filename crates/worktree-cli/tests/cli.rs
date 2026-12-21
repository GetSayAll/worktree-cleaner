use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use worktree_core::{
    ArtifactRecord, CleanupPlan, CloneRetirement, HygieneReport, ProjectSnapshot, Reason,
    ReasonCode, SafetyAssessment, SafetyStatus, WorktreeRecord, SNAPSHOT_SCHEMA_VERSION,
};

fn wtc(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_wtc"))
        .args(args)
        .output()
        .expect("run wtc")
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn init_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init", "-q"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.com"]);
    fs::write(dir.join("README.md"), "hello\n").expect("write readme");
    run(&["add", "README.md"]);
    run(&["commit", "-q", "-m", "init"]);
}

fn safe_assessment(code: ReasonCode) -> SafetyAssessment {
    SafetyAssessment {
        status: SafetyStatus::Safe,
        reasons: vec![Reason::safe(code, "safe", "fixture")],
    }
}

fn sample_worktree(path: &str, status: SafetyStatus, size: Option<u64>) -> WorktreeRecord {
    let safety = match status {
        SafetyStatus::Safe => safe_assessment(ReasonCode::WtClean),
        SafetyStatus::Review => SafetyAssessment {
            status: SafetyStatus::Review,
            reasons: vec![Reason::review(
                ReasonCode::WtUnmerged,
                "unmerged",
                "fixture",
            )],
        },
        SafetyStatus::Unsafe => SafetyAssessment {
            status: SafetyStatus::Unsafe,
            reasons: vec![Reason::blocking(ReasonCode::WtDirty, "dirty", "fixture")],
        },
    };
    WorktreeRecord {
        path: path.to_string(),
        branch: Some("feature/x".to_string()),
        head: Some("abc1234".to_string()),
        is_main: false,
        is_detached: false,
        is_locked: false,
        is_prunable: false,
        dirty_files: 0,
        untracked_files: 0,
        untracked_file_list: Vec::new(),
        ahead: 0,
        behind: 0,
        has_upstream: true,
        merged_into_default: Some(true),
        absorbed_into_default: false,
        stash_count: 0,
        last_updated_at: None,
        agent: None,
        size_bytes: size,
        safety,
    }
}

fn sample_artifact(path: &str, owner: Option<&str>, size: Option<u64>) -> ArtifactRecord {
    ArtifactRecord {
        path: path.to_string(),
        kind: "node_modules".to_string(),
        ecosystem: "node".to_string(),
        project_root: "/repo".to_string(),
        worktree_path: owner.map(ToString::to_string),
        size_bytes: size,
        file_count: 2,
        last_updated_at: None,
        git_ignored: Some(true),
        git_tracked: Some(false),
        is_symlink: false,
        symlink_target: None,
        safety: safe_assessment(ReasonCode::AfRebuildable),
    }
}

fn sample_snapshot(
    worktrees: Vec<WorktreeRecord>,
    artifacts: Vec<ArtifactRecord>,
) -> ProjectSnapshot {
    ProjectSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        root: "/repo".to_string(),
        scanned_at: "2026-01-01T00:00:00Z".to_string(),
        default_branch: Some("main".to_string()),
        worktrees,
        artifacts,
        clone_retirement: CloneRetirement {
            eligible: false,
            main_path: "/repo".to_string(),
            linked_worktrees: Vec::new(),
            reasons: Vec::new(),
        },
        hygiene: HygieneReport {
            rules: Vec::new(),
            findings: Vec::new(),
            warnings: Vec::new(),
        },
        warnings: Vec::new(),
    }
}

fn write_json<T: serde::Serialize>(dir: &Path, name: &str, value: &T) -> String {
    let path = dir.join(name);
    fs::write(&path, serde_json::to_string_pretty(value).unwrap()).expect("write json");
    path.display().to_string()
}

#[test]
fn help_and_version_succeed() {
    let help = wtc(&["--help"]);
    assert!(help.status.success(), "{}", stderr(&help));
    assert!(stdout(&help).contains("scan"));
    let version = wtc(&["--version"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn scan_uses_distinct_exit_codes_for_path_failures() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let missing = temp.path().join("missing");
    let missing_out = wtc(&["scan", missing.to_str().unwrap(), "--json"]);
    assert_eq!(
        missing_out.status.code(),
        Some(3),
        "{}",
        stderr(&missing_out)
    );
    assert!(stderr(&missing_out).contains("does not exist"));

    let not_repo = wtc(&["scan", temp.path().to_str().unwrap(), "--json"]);
    assert_eq!(not_repo.status.code(), Some(4), "{}", stderr(&not_repo));
    assert!(stderr(&not_repo).contains("not a Git repository"));

    let bad_flag = wtc(&["scan", "--no-such-flag"]);
    assert_eq!(bad_flag.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn scan_reports_permission_denied_as_exit_5() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::TempDir::new().expect("temp dir");
    let locked = temp.path().join("locked");
    let child = locked.join("repo");
    fs::create_dir_all(&child).expect("locked repo dir");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("lock dir");

    let output = wtc(&["scan", child.to_str().unwrap(), "--json"]);
    let code = output.status.code();
    let message = stderr(&output);

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("unlock dir");
    assert_eq!(code, Some(5), "{message}");
    assert!(message.contains("permission denied"));
}

#[test]
fn scan_json_matches_the_snapshot_contract_and_leaves_the_repository_unchanged() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let repo = temp.path().join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    init_git_repo(&repo);

    let before = fs::read_dir(&repo).expect("read dir").count();
    let output = wtc(&["scan", repo.to_str().unwrap(), "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let snapshot: ProjectSnapshot =
        serde_json::from_str(&stdout(&output)).expect("parse snapshot JSON");
    assert_eq!(snapshot.schema_version, SNAPSHOT_SCHEMA_VERSION);
    assert_eq!(snapshot.worktrees.len(), 1, "the main worktree is reported");
    assert_eq!(snapshot.worktrees[0].safety.status, SafetyStatus::Unsafe);
    assert!(snapshot.worktrees[0]
        .safety
        .reasons
        .iter()
        .any(|reason| reason.code == ReasonCode::WtMain));
    let after = fs::read_dir(&repo).expect("read dir").count();
    assert_eq!(
        before, after,
        "scan must not create files in the repository"
    );

    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo)
        .output()
        .expect("git status");
    assert!(status.status.success());
    assert!(status.stdout.is_empty());
}

#[test]
fn scan_leaves_directory_mtimes_unchanged() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let repo = temp.path().join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    init_git_repo(&repo);
    let target = repo.join("node_modules");
    fs::create_dir_all(target.join("pkg")).expect("target dir");
    fs::write(target.join("pkg").join("index.js"), "module.exports = 1;\n").expect("target file");

    let root_before = fs::metadata(&repo)
        .expect("repo metadata")
        .modified()
        .expect("repo mtime");
    let target_before = fs::metadata(&target)
        .expect("target metadata")
        .modified()
        .expect("target mtime");

    let output = wtc(&["scan", repo.to_str().unwrap(), "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let root_after = fs::metadata(&repo)
        .expect("repo metadata")
        .modified()
        .expect("repo mtime");
    let target_after = fs::metadata(&target)
        .expect("target metadata")
        .modified()
        .expect("target mtime");
    assert_eq!(
        root_before, root_after,
        "scan changed the repository root mtime"
    );
    assert_eq!(
        target_before, target_after,
        "scan changed an artifact directory mtime"
    );
}

#[test]
fn scan_output_option_writes_the_snapshot_file() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let repo = temp.path().join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    init_git_repo(&repo);
    let out_file = temp.path().join("snapshot.json");

    let output = wtc(&[
        "scan",
        repo.to_str().unwrap(),
        "--output",
        out_file.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = fs::read_to_string(&out_file).expect("read snapshot");
    let snapshot: ProjectSnapshot = serde_json::from_str(&text).expect("parse snapshot");
    assert_eq!(snapshot.schema_version, SNAPSHOT_SCHEMA_VERSION);
}

#[test]
fn plan_selects_safe_items_and_refuses_an_unsafe_selection() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let snapshot = sample_snapshot(
        vec![
            sample_worktree("/repo-wt", SafetyStatus::Safe, Some(20 * 1024 * 1024)),
            sample_worktree("/repo-dirty", SafetyStatus::Unsafe, Some(20 * 1024 * 1024)),
        ],
        vec![sample_artifact(
            "/repo/node_modules",
            None,
            Some(30 * 1024 * 1024),
        )],
    );
    let snapshot_path = write_json(temp.path(), "snapshot.json", &snapshot);

    let output = wtc(&["plan", &snapshot_path, "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let plan: CleanupPlan = serde_json::from_str(&stdout(&output)).expect("parse plan");
    assert_eq!(plan.worktree_removals.len(), 1);
    assert_eq!(plan.trash_moves.len(), 1);
    assert_eq!(plan.excluded_unsafe, 1);

    let refused = wtc(&["plan", &snapshot_path, "--select", "/repo-dirty"]);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(stderr(&refused).contains("Unsafe"));
}

#[test]
fn plan_and_clean_round_trip_a_high_risk_plan_and_require_acknowledgement() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let mut record = sample_worktree("/repo-wt", SafetyStatus::Safe, Some(20 * 1024 * 1024));
    record.untracked_files = 1;
    record.untracked_file_list = vec!["notes.md".to_string()];
    let snapshot = sample_snapshot(vec![record], Vec::new());
    let snapshot_path = write_json(temp.path(), "snapshot.json", &snapshot);
    let plan_path = temp.path().join("plan.json");

    let planned = wtc(&[
        "plan",
        &snapshot_path,
        "--output",
        plan_path.to_str().unwrap(),
    ]);
    assert_eq!(planned.status.code(), Some(0), "{}", stderr(&planned));
    let plan: CleanupPlan =
        serde_json::from_str(&fs::read_to_string(&plan_path).expect("read plan"))
            .expect("parse plan");
    assert!(plan.worktree_removals[0].force);
    assert!(!plan.ack_reasons.is_empty());

    let refused = wtc(&[
        "clean",
        "--plan",
        plan_path.to_str().unwrap(),
        "--snapshot",
        &snapshot_path,
        "--log",
        temp.path().join("operations.log").to_str().unwrap(),
    ]);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(stderr(&refused).contains("--acknowledge"));
}

#[test]
fn clean_skips_a_vanished_target_and_reports_the_outcome() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let missing = temp.path().join("node_modules");
    let mut snapshot = sample_snapshot(
        Vec::new(),
        vec![sample_artifact(
            missing.to_str().unwrap(),
            None,
            Some(20 * 1024 * 1024),
        )],
    );
    snapshot.root = temp.path().to_string_lossy().into_owned();
    snapshot.artifacts[0].project_root = temp.path().to_string_lossy().into_owned();
    let snapshot_path = write_json(temp.path(), "snapshot.json", &snapshot);
    let plan_path = temp.path().join("plan.json");
    let planned = wtc(&[
        "plan",
        &snapshot_path,
        "--output",
        plan_path.to_str().unwrap(),
    ]);
    assert_eq!(planned.status.code(), Some(0), "{}", stderr(&planned));

    let log = temp.path().join("operations.log");
    let cleaned = wtc(&[
        "clean",
        "--plan",
        plan_path.to_str().unwrap(),
        "--snapshot",
        &snapshot_path,
        "--log",
        log.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(cleaned.status.code(), Some(0), "{}", stderr(&cleaned));
    let outcome: Value = serde_json::from_str(&stdout(&cleaned)).expect("parse outcome");
    assert_eq!(outcome["entries"][0]["result"], "skipped");
    assert_eq!(outcome["entries"][0]["detail_code"], "artifact.vanished");
}

#[test]
fn clean_exits_nonzero_when_the_audit_log_cannot_be_written() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let missing = temp.path().join("node_modules");
    let mut snapshot = sample_snapshot(
        Vec::new(),
        vec![sample_artifact(
            missing.to_str().unwrap(),
            None,
            Some(20 * 1024 * 1024),
        )],
    );
    snapshot.root = temp.path().to_string_lossy().into_owned();
    snapshot.artifacts[0].project_root = temp.path().to_string_lossy().into_owned();
    let snapshot_path = write_json(temp.path(), "snapshot.json", &snapshot);
    let plan_path = temp.path().join("plan.json");
    let planned = wtc(&[
        "plan",
        &snapshot_path,
        "--output",
        plan_path.to_str().unwrap(),
    ]);
    assert_eq!(planned.status.code(), Some(0), "{}", stderr(&planned));

    // A directory cannot be opened as the append-only log file.
    let log_dir = temp.path().join("not-a-file");
    fs::create_dir_all(&log_dir).expect("log dir");
    let cleaned = wtc(&[
        "clean",
        "--plan",
        plan_path.to_str().unwrap(),
        "--snapshot",
        &snapshot_path,
        "--log",
        log_dir.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(cleaned.status.code(), Some(1), "{}", stderr(&cleaned));
    assert!(
        stderr(&cleaned).contains("operation log could not be written"),
        "{}",
        stderr(&cleaned)
    );
}

#[test]
fn clean_refuses_blockers_and_a_newer_snapshot_schema() {
    let temp = tempfile::TempDir::new().expect("temp dir");
    let snapshot = sample_snapshot(
        Vec::new(),
        vec![sample_artifact("/repo/dist", None, Some(20 * 1024 * 1024))],
    );
    let snapshot_path = write_json(temp.path(), "snapshot.json", &snapshot);
    let mut plan: CleanupPlan = serde_json::from_value(serde_json::json!({
        "worktree_removals": [],
        "trash_moves": [{
            "kind": "artifact",
            "path": "/repo/dist",
            "artifact_kind": "node_modules",
            "size_bytes": 20_971_520,
            "file_count": 2,
            "bundled_with_worktree": null
        }],
        "excluded_unsafe": 0,
        "total_bytes": 20_971_520,
        "total_bytes_unknown": 0,
        "blockers": [],
        "ack_reasons": []
    }))
    .expect("plan");
    plan.blockers = vec!["Protected path: /repo/dist".to_string()];
    let plan_path = write_json(temp.path(), "blocked.json", &plan);
    let refused = wtc(&["clean", "--plan", &plan_path, "--snapshot", &snapshot_path]);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(stderr(&refused).contains("blockers"));

    let mut newer = snapshot;
    newer.schema_version = SNAPSHOT_SCHEMA_VERSION + 1;
    let newer_path = write_json(temp.path(), "newer.json", &newer);
    let upgrade = wtc(&["plan", &newer_path]);
    assert_eq!(upgrade.status.code(), Some(1), "{}", stderr(&upgrade));
    assert!(stderr(&upgrade).contains("newer"));
}

#[test]
fn skill_prints_the_agent_skill_document() {
    let output = wtc(&["skill"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("name: worktree-cleaner"));
    assert!(text.contains("wtc scan"));
}
