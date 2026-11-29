//! Docker inventory and explicitly confirmed native container removal.
//!
//! `docker system df` describes aggregate resource use. `docker ps -a` describes
//! individual containers, which is what an object-level cleanup needs. This module
//! never reads Docker's data directory and never runs a broad `docker system prune`.
//!
//! A stopped container is `Review`, not `Safe`: its writable layer can hold data
//! that is not in an image or a repository. A running, paused, or restarting
//! container is `Unsafe`. The reader must select a stopped container and confirm
//! that native removal is permanent; the command is `docker rm`, never `rm -rf`,
//! and it is not sent through the Trash.

#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::cleanup::{ExecuteOptions, ExecutionOutcome};
use crate::log;
use crate::reason::{Reason, ReasonCode, SafetyAssessment, SafetyStatus};
use crate::surface::{SurfaceId, SurfaceRecord};
use crate::timefmt::format_rfc3339;
use crate::{DetailArg, DetailCode, ExecutionResult, HistoryAction, HistoryEntry, ResultEntry};

pub const CONTAINER_SCHEMA_VERSION: u32 = 2;

/// One row from `docker system df`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerRow {
    pub kind: String,
    /// Docker's active count, when the output parses as a number.
    pub active: Option<u64>,
    pub total_count: u64,
    /// Docker's own human-readable size string. This surface does not convert it
    /// to bytes, because Docker reports a mixture of units and the page only shows
    /// the tool's answer.
    pub size: String,
    /// Docker's own human-readable reclaimable string.
    pub reclaimable: String,
}

/// One individual Docker container from `docker ps -a`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerRecord {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Docker's `State` field, e.g. `exited`, `created`, or `running`.
    pub state: String,
    pub status: String,
    pub created_at: String,
    pub safety: SafetyAssessment,
}

impl SurfaceRecord for ContainerRecord {
    fn target(&self) -> &str {
        &self.id
    }

    fn size_bytes(&self) -> Option<u64> {
        None
    }

    fn safety(&self) -> &SafetyAssessment {
        &self.safety
    }
}

/// The Docker inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerSnapshot {
    pub schema_version: u32,
    pub surface: SurfaceId,
    /// False when Docker is unavailable or the aggregate report failed.
    pub available: bool,
    pub scanned_at: String,
    /// Aggregate rows from `docker system df`.
    pub rows: Vec<ContainerRow>,
    /// Individual containers from `docker ps -a`.
    pub containers: Vec<ContainerRecord>,
    pub warnings: Vec<String>,
}

/// One stopped container selected for native removal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerDeletion {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub created_at: String,
    pub safety_status: SafetyStatus,
}

/// A Docker container cleanup plan. It is separate from every other surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerPlan {
    pub deletions: Vec<ContainerDeletion>,
    pub blockers: Vec<String>,
    /// Always contains `permanent` when a deletion is present.
    pub ack_reasons: Vec<String>,
    pub permanent: bool,
}

/// The process boundary, so tests do not need a running Docker daemon.
pub trait DockerRunner {
    fn run(&self, args: &[&str]) -> Result<String, String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessDocker;

impl DockerRunner for ProcessDocker {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new(docker_program())
            .args(args)
            .output()
            .map_err(|error| format!("docker could not be started: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "docker {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// Resolves the Docker CLI without relying on a launchd `PATH`.
///
/// A Finder-launched macOS app inherits `/usr/bin:/bin:/usr/sbin:/sbin`; Docker
/// Desktop installs its CLI outside that set. The known install locations cover
/// Docker Desktop and Homebrew on both Mac architectures. A development terminal
/// still finds `docker` through its inherited `PATH` when none of them exists.
fn docker_program() -> std::ffi::OsString {
    #[cfg(target_os = "macos")]
    {
        let mut candidates = vec![
            PathBuf::from("/usr/local/bin/docker"),
            PathBuf::from("/opt/homebrew/bin/docker"),
            PathBuf::from("/Applications/Docker.app/Contents/Resources/bin/docker"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(
                PathBuf::from(home).join("Applications/Docker.app/Contents/Resources/bin/docker"),
            );
        }
        if let Some(found) = candidates.into_iter().find(|path| path.is_file()) {
            return found.into_os_string();
        }
    }
    std::ffi::OsString::from("docker")
}

/// Reads Docker's aggregate report and individual container list.
pub fn scan_containers_with_runner<R: DockerRunner>(runner: &R) -> ContainerSnapshot {
    let scanned_at = format_rfc3339(SystemTime::now());
    let mut warnings = Vec::new();
    let (rows, available) = match runner.run(&["system", "df", "--format", "{{json .}}"]) {
        Ok(output) => {
            let mut rows = Vec::new();
            for line in output.lines().filter(|line| !line.trim().is_empty()) {
                match serde_json::from_str::<DockerRow>(line) {
                    Ok(row) => rows.push(row.into()),
                    Err(error) => warnings.push(format!(
                        "a Docker size row could not be parsed and was skipped: {error}"
                    )),
                }
            }
            (rows, true)
        }
        Err(error) => {
            warnings.push(format!("the container inventory is unavailable: {error}"));
            (Vec::new(), false)
        }
    };
    let containers = read_containers(runner, &mut warnings);
    ContainerSnapshot {
        schema_version: CONTAINER_SCHEMA_VERSION,
        surface: SurfaceId::Containers,
        available,
        scanned_at,
        rows,
        containers,
        warnings,
    }
}

/// The page's Docker inventory.
pub fn scan_containers() -> ContainerSnapshot {
    scan_containers_with_runner(&ProcessDocker)
}

/// Reads the individual container list. A parse failure is a warning, not an
/// empty-success: the page must show that Docker answered but some objects are
/// missing.
fn read_containers<R: DockerRunner>(
    runner: &R,
    warnings: &mut Vec<String>,
) -> Vec<ContainerRecord> {
    let output = match runner.run(&["ps", "-a", "--format", "{{json .}}"]) {
        Ok(output) => output,
        Err(error) => {
            warnings.push(format!("the Docker container list is unavailable: {error}"));
            return Vec::new();
        }
    };
    let mut records = Vec::new();
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        match serde_json::from_str::<DockerContainerRow>(line) {
            Ok(row) => records.push(row.into_record()),
            Err(error) => warnings.push(format!(
                "a Docker container row could not be parsed and was skipped: {error}"
            )),
        }
    }
    records.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.id.cmp(&right.id))
    });
    records
}

fn fresh_containers<R: DockerRunner>(runner: &R) -> Result<Vec<ContainerRecord>, String> {
    let mut warnings = Vec::new();
    let records = read_containers(runner, &mut warnings);
    if let Some(error) = warnings.into_iter().next() {
        return Err(error);
    }
    Ok(records)
}

/// Builds a plan from selected container IDs. Only stopped containers currently
/// marked `Review` are accepted.
pub fn plan_containers(snapshot: &ContainerSnapshot, selected: &[String]) -> ContainerPlan {
    let mut deletions = Vec::new();
    let mut blockers = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in selected {
        if !seen.insert(id.as_str()) {
            continue;
        }
        let Some(record) = snapshot.containers.iter().find(|record| record.id == *id) else {
            blockers.push(format!("{id} is no longer in the Docker inventory"));
            continue;
        };
        if record.safety.status == SafetyStatus::Unsafe || !is_stopped(&record.state) {
            blockers.push(format!(
                "{} is not stopped; Docker must not remove it",
                record.name
            ));
            continue;
        }
        deletions.push(ContainerDeletion {
            id: record.id.clone(),
            name: record.name.clone(),
            image: record.image.clone(),
            state: record.state.clone(),
            status: record.status.clone(),
            created_at: record.created_at.clone(),
            safety_status: record.safety.status,
        });
    }
    let ack_reasons = if deletions.is_empty() {
        Vec::new()
    } else {
        vec!["permanent".to_string()]
    };
    ContainerPlan {
        deletions,
        blockers,
        ack_reasons,
        permanent: true,
    }
}

/// Re-reads Docker's container list and refuses a plan whose state moved.
pub fn recheck_container_plan<R: DockerRunner>(
    plan: &ContainerPlan,
    runner: &R,
) -> Result<(), String> {
    let current = fresh_containers(runner)?;
    for item in &plan.deletions {
        let Some(record) = current.iter().find(|record| record.id == item.id) else {
            return Err(format!(
                "{} is no longer in the Docker inventory",
                item.name
            ));
        };
        if !is_stopped(&record.state) || record.safety.status != item.safety_status {
            return Err(format!("{} is no longer stopped", item.name));
        }
    }
    Ok(())
}

/// Removes selected stopped containers with Docker's native command. The command
/// is permanent and is not routed through the Trash.
pub fn execute_container_plan<R: DockerRunner>(
    plan: &ContainerPlan,
    runner: &R,
    opts: &ExecuteOptions,
) -> Result<ExecutionOutcome, String> {
    if !plan.blockers.is_empty() {
        return Err("the Docker plan has blockers".to_string());
    }
    if plan.deletions.is_empty() {
        return Ok(empty_outcome());
    }
    if !plan.ack_reasons.iter().any(|reason| reason == "permanent") {
        return Err("the Docker plan has no permanent-deletion acknowledgement".to_string());
    }
    let current = fresh_containers(runner)?;
    let mut audit = ContainerAudit::default();
    for item in &plan.deletions {
        let Some(record) = current.iter().find(|record| record.id == item.id) else {
            audit.push(
                item,
                ExecutionResult::Skipped,
                DetailCode::DockerNotInScan,
                &[],
            );
            continue;
        };
        if !is_stopped(&record.state) || record.safety.status != item.safety_status {
            audit.push(
                item,
                ExecutionResult::Skipped,
                DetailCode::DockerNoLongerStopped,
                &[],
            );
            continue;
        }
        match runner.run(&["rm", &item.id]) {
            Ok(_) => {
                let after = fresh_containers(runner);
                match after {
                    Ok(records) if !records.iter().any(|record| record.id == item.id) => {
                        audit.push(item, ExecutionResult::Ok, DetailCode::DockerRemoved, &[]);
                    }
                    Ok(_) => audit.push(
                        item,
                        ExecutionResult::Failed,
                        DetailCode::DockerStillPresent,
                        &[],
                    ),
                    Err(error) => audit.push(
                        item,
                        ExecutionResult::Failed,
                        DetailCode::DockerStillPresent,
                        &[("error", DetailArg::Text(error))],
                    ),
                }
            }
            Err(error) => audit.push(
                item,
                ExecutionResult::Failed,
                DetailCode::DockerRemoveFailed,
                &[("error", DetailArg::Text(error))],
            ),
        }
    }
    let log_error = opts
        .log_path
        .as_ref()
        .and_then(|path| log::append(path, &audit.history).err())
        .map(|error| {
            format!(
                "{} ({error})",
                opts.log_path
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string())
            )
        });
    Ok(ExecutionOutcome {
        entries: audit.entries,
        history: audit.history,
        log_error,
    })
}

const fn empty_outcome() -> ExecutionOutcome {
    ExecutionOutcome {
        entries: Vec::new(),
        history: Vec::new(),
        log_error: None,
    }
}

fn is_stopped(state: &str) -> bool {
    matches!(
        state.to_ascii_lowercase().as_str(),
        "exited" | "created" | "dead"
    )
}

fn container_safety(state: &str) -> SafetyAssessment {
    let lower = state.to_ascii_lowercase();
    let reasons = if matches!(lower.as_str(), "running" | "paused" | "restarting") {
        vec![Reason::blocking(
            ReasonCode::DkRunning,
            "the container is in use",
            format!("Docker reports state={state}"),
        )]
    } else if is_stopped(&lower) {
        vec![Reason::review(
            ReasonCode::DkStopped,
            "the stopped container may hold local data",
            format!("Docker reports state={state}; its writable layer is not an image"),
        )]
    } else {
        vec![Reason::review(
            ReasonCode::DkStopped,
            "the container is not proven stopped",
            format!("Docker reports state={state}"),
        )]
    };
    SafetyAssessment::from_reasons(reasons)
}

#[derive(Default)]
struct ContainerAudit {
    entries: Vec<ResultEntry>,
    history: Vec<HistoryEntry>,
}

impl ContainerAudit {
    fn push(
        &mut self,
        item: &ContainerDeletion,
        result: ExecutionResult,
        code: DetailCode,
        args: &[(&str, DetailArg)],
    ) {
        let detail_args: std::collections::BTreeMap<String, DetailArg> = args
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect();
        self.entries.push(ResultEntry {
            action: HistoryAction::DockerRemove,
            target: item.id.clone(),
            result,
            detail_code: Some(code),
            detail_args: detail_args.clone(),
            detail: None,
            size_bytes: None,
        });
        self.history.push(HistoryEntry {
            at: format_rfc3339(SystemTime::now()),
            action: HistoryAction::DockerRemove,
            target: format!("{} ({})", item.name, item.id),
            reason_code: Some(ReasonCode::DkStopped),
            reason: None,
            result,
            size_bytes: None,
            detail_code: Some(code),
            detail_args,
            detail: None,
        });
    }
}

#[derive(Debug, Deserialize)]
struct DockerRow {
    #[serde(rename = "Type")]
    kind: String,
    #[serde(rename = "Active", default)]
    active: Option<String>,
    #[serde(rename = "TotalCount", default)]
    total_count: Option<String>,
    #[serde(rename = "Size", default)]
    size: String,
    #[serde(rename = "Reclaimable", default)]
    reclaimable: String,
}

impl From<DockerRow> for ContainerRow {
    fn from(row: DockerRow) -> Self {
        Self {
            kind: row.kind,
            active: row.active.as_deref().and_then(|text| text.parse().ok()),
            total_count: row
                .total_count
                .as_deref()
                .and_then(|text| text.parse().ok())
                .unwrap_or(0),
            size: row.size,
            reclaimable: row.reclaimable,
        }
    }
}

#[derive(Debug, Deserialize)]
struct DockerContainerRow {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "Names", default)]
    name: String,
    #[serde(rename = "Image", default)]
    image: String,
    #[serde(rename = "State", default)]
    state: String,
    #[serde(rename = "Status", default)]
    status: String,
    #[serde(rename = "CreatedAt", default)]
    created_at: String,
}

impl DockerContainerRow {
    fn into_record(self) -> ContainerRecord {
        let safety = container_safety(&self.state);
        ContainerRecord {
            id: self.id,
            name: self.name,
            image: self.image,
            state: self.state,
            status: self.status,
            created_at: self.created_at,
            safety,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        execute_container_plan, plan_containers, scan_containers_with_runner, ContainerRow,
        DockerRunner,
    };
    use std::cell::RefCell;

    const DF: &str = "{\"Active\":\"7\",\"Reclaimable\":\"8.34GB (82%)\",\"Size\":\"10.05GB\",\"TotalCount\":\"27\",\"Type\":\"Images\"}\n";
    const PS: &str = concat!(
        "{\"ID\":\"aaa\",\"Names\":\"web\",\"Image\":\"nginx:latest\",\"State\":\"exited\",\"Status\":\"Exited (0) 2 days ago\",\"CreatedAt\":\"2026-11-20 10:00:00 +0800 CST\"}\n",
        "{\"ID\":\"bbb\",\"Names\":\"api\",\"Image\":\"app:latest\",\"State\":\"running\",\"Status\":\"Up 2 hours\",\"CreatedAt\":\"2026-11-29 10:00:00 +0800 CST\"}\n"
    );

    struct FakeDocker {
        df: Result<String, String>,
        ps: Result<String, String>,
        removed: RefCell<Vec<String>>,
    }

    impl FakeDocker {
        fn new(df: Result<String, String>, ps: Result<String, String>) -> Self {
            Self {
                df,
                ps,
                removed: RefCell::new(Vec::new()),
            }
        }
    }

    impl DockerRunner for FakeDocker {
        fn run(&self, args: &[&str]) -> Result<String, String> {
            match args {
                ["system", "df", ..] => self.df.clone(),
                ["ps", ..] => {
                    if self.removed.borrow().is_empty() {
                        self.ps.clone()
                    } else {
                        Ok(String::new())
                    }
                }
                ["rm", id] => {
                    self.removed.borrow_mut().push((*id).to_string());
                    Ok(String::new())
                }
                _ => Ok(String::new()),
            }
        }
    }

    #[test]
    fn docker_system_df_is_parsed_as_report_rows() {
        let snapshot =
            scan_containers_with_runner(&FakeDocker::new(Ok(DF.to_string()), Ok(PS.to_string())));
        assert!(snapshot.available);
        assert_eq!(snapshot.rows.len(), 1);
        assert_eq!(
            snapshot.rows[0],
            ContainerRow {
                kind: "Images".to_string(),
                active: Some(7),
                total_count: 27,
                size: "10.05GB".to_string(),
                reclaimable: "8.34GB (82%)".to_string(),
            }
        );
        assert_eq!(snapshot.containers.len(), 2);
        assert_eq!(snapshot.containers[0].name, "api");
        assert_eq!(snapshot.containers[1].name, "web");
    }

    #[test]
    fn a_running_container_is_unsafe_and_a_stopped_one_is_review() {
        let snapshot =
            scan_containers_with_runner(&FakeDocker::new(Ok(DF.to_string()), Ok(PS.to_string())));
        let stopped = snapshot
            .containers
            .iter()
            .find(|record| record.id == "aaa")
            .expect("stopped");
        let running = snapshot
            .containers
            .iter()
            .find(|record| record.id == "bbb")
            .expect("running");
        assert_eq!(stopped.safety.status, crate::reason::SafetyStatus::Review);
        assert_eq!(running.safety.status, crate::reason::SafetyStatus::Unsafe);
    }

    #[test]
    fn a_running_container_cannot_enter_a_plan_and_a_stopped_one_can() {
        let snapshot =
            scan_containers_with_runner(&FakeDocker::new(Ok(DF.to_string()), Ok(PS.to_string())));
        let plan = plan_containers(&snapshot, &["bbb".to_string(), "aaa".to_string()]);
        assert_eq!(plan.deletions.len(), 1);
        assert_eq!(plan.deletions[0].id, "aaa");
        assert_eq!(plan.blockers.len(), 1);
        assert!(plan.permanent);
    }

    #[test]
    fn a_container_removal_is_permanent_and_verified() {
        let snapshot =
            scan_containers_with_runner(&FakeDocker::new(Ok(DF.to_string()), Ok(PS.to_string())));
        let plan = plan_containers(&snapshot, &["aaa".to_string()]);
        let runner = FakeDocker::new(Ok(DF.to_string()), Ok(PS.to_string()));
        let outcome = execute_container_plan(
            &plan,
            &runner,
            &crate::cleanup::ExecuteOptions {
                log_path: None,
                ..crate::cleanup::ExecuteOptions::default()
            },
        )
        .expect("execute");
        assert_eq!(runner.removed.borrow().as_slice(), ["aaa"]);
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Ok);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::DockerRemoved)
        );
    }

    #[test]
    #[ignore = "reads the real Docker daemon"]
    fn real_docker_inventory_parses() {
        let snapshot = super::scan_containers();
        assert!(snapshot.available);
        assert_eq!(snapshot.schema_version, super::CONTAINER_SCHEMA_VERSION);
        assert_ne!(snapshot.rows, Vec::new());
        assert_ne!(snapshot.containers, Vec::new());
    }

    #[test]
    fn an_unavailable_docker_is_reported_not_treated_as_empty_success() {
        let snapshot = scan_containers_with_runner(&FakeDocker::new(
            Err("docker: command not found".to_string()),
            Err("docker: command not found".to_string()),
        ));
        assert!(!snapshot.available);
        assert_eq!(snapshot.rows, Vec::new());
        assert_eq!(snapshot.containers, Vec::new());
        assert_eq!(snapshot.warnings.len(), 2);
    }
}
