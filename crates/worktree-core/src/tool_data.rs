//! Tool-data inventory and its narrowly scoped cleanup path.
//!
//! The reader selects one development tool's data directory. The inventory lists
//! its immediate child directories and marks a child as a cache only when its
//! `CACHEDIR.TAG` carries the standard signature. Cleanup is limited to those
//! tagged, currently Safe children: unknown directories, session histories,
//! transcripts, memories, credentials, and evidence are never candidates.
//!
//! The plan and executor are separate from the project and system-cache plans.
//! A selected cache moves through the system Trash, so the run is recoverable; its
//! path, size, activity, tag, and safety level are re-read before the move.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::artifact::measure_dir;
use crate::cleanup::{move_to_trash, ExecuteOptions, ExecutionOutcome};
use crate::log;
use crate::path::{
    expand_tilde, host_path, validate_path_for_deletion, whitelist_hit, DeletionContext,
};
use crate::reason::{Reason, ReasonCode, SafetyAssessment, SafetyStatus};
use crate::surface::{SurfaceId, SurfaceRecord};
use crate::timefmt::{elapsed_days, format_rfc3339, humanize_days};
use crate::{DetailArg, DetailCode, ExecutionResult, HistoryAction, HistoryEntry, ResultEntry};

/// Contract version of the tool-data inventory. Separate from every other
/// surface.
pub const TOOL_DATA_SCHEMA_VERSION: u32 = 1;

/// Whether one child directory is a cache or an unknown tool directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolDataKind {
    Cache,
    Unknown,
}

/// One immediate child of the selected tool directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDataRecord {
    pub path: String,
    pub name: String,
    pub kind: ToolDataKind,
    /// `None` = unmeasurable; never rendered as 0.
    pub size_bytes: Option<u64>,
    pub file_count: u64,
    pub last_updated_at: Option<String>,
    /// True only when a `CACHEDIR.TAG` file carries the standard signature.
    /// Nothing else is cache evidence.
    pub cache_tag: bool,
    pub safety: SafetyAssessment,
}

impl SurfaceRecord for ToolDataRecord {
    fn target(&self) -> &str {
        &self.path
    }

    fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }

    fn safety(&self) -> &SafetyAssessment {
        &self.safety
    }
}

/// The tool-data inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDataSnapshot {
    pub schema_version: u32,
    pub surface: SurfaceId,
    pub root: String,
    pub scanned_at: String,
    pub records: Vec<ToolDataRecord>,
    pub warnings: Vec<String>,
    /// Immediate children deliberately omitted because their names identify
    /// sessions, transcripts, memories, credentials, or evidence.
    pub excluded: u32,
}

/// One tagged cache selected for the system Trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDataDeletion {
    pub path: String,
    pub name: String,
    pub size_bytes: Option<u64>,
    pub file_count: u64,
    pub last_updated_at: Option<String>,
    pub cache_tag: bool,
    /// The safety level the plan was built from. A level change is a refusal.
    pub safety_status: SafetyStatus,
}

/// A tool-data cleanup plan. It is not a `CleanupPlan` and cannot carry a
/// project, cache, or simulator item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDataPlan {
    pub deletions: Vec<ToolDataDeletion>,
    pub total_bytes: u64,
    pub total_bytes_unknown: u32,
    pub blockers: Vec<String>,
    /// Empty today: the action is recoverable through the system Trash. Kept so
    /// the UI can add a high-risk confirmation without changing the contract.
    pub ack_reasons: Vec<String>,
}

/// Builds a plan from selected paths. Only a standard tagged cache that is
/// currently Safe is accepted; any other selection becomes a blocker.
pub fn plan_tool_data(snapshot: &ToolDataSnapshot, selected: &[String]) -> ToolDataPlan {
    let mut deletions = Vec::new();
    let mut blockers = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in selected {
        if !seen.insert(path.as_str()) {
            continue;
        }
        let Some(record) = snapshot.records.iter().find(|record| record.path == *path) else {
            blockers.push(format!("{path} is no longer in the tool-data inventory"));
            continue;
        };
        if record.kind != ToolDataKind::Cache || !record.cache_tag {
            blockers.push(format!(
                "{} is not a proven cache: no valid CACHEDIR.TAG signature",
                record.name
            ));
            continue;
        }
        if record.safety.status != SafetyStatus::Safe {
            blockers.push(format!(
                "{} is not safe to move: {}",
                record.name,
                record
                    .safety
                    .reasons
                    .iter()
                    .max_by_key(|reason| reason.severity)
                    .map_or("a check did not pass", |reason| reason.text.as_str())
            ));
            continue;
        }
        deletions.push(ToolDataDeletion {
            path: record.path.clone(),
            name: record.name.clone(),
            size_bytes: record.size_bytes,
            file_count: record.file_count,
            last_updated_at: record.last_updated_at.clone(),
            cache_tag: record.cache_tag,
            safety_status: record.safety.status,
        });
    }
    let total_bytes = deletions.iter().filter_map(|item| item.size_bytes).sum();
    let total_bytes_unknown = deletions
        .iter()
        .filter(|item| item.size_bytes.is_none())
        .count()
        .try_into()
        .unwrap_or(u32::MAX);
    ToolDataPlan {
        deletions,
        total_bytes,
        total_bytes_unknown,
        blockers,
        ack_reasons: Vec::new(),
    }
}

/// Re-reads the inventory and refuses a plan whose decision facts moved.
pub fn recheck_tool_data_plan(
    plan: &ToolDataPlan,
    snapshot: &ToolDataSnapshot,
    options: &ToolDataScanOptions,
) -> Result<(), String> {
    let current = scan_tool_data(Path::new(&snapshot.root), options)?;
    for item in &plan.deletions {
        let Some(record) = current
            .records
            .iter()
            .find(|record| record.path == item.path)
        else {
            return Err(format!(
                "{} is no longer in the tool-data inventory",
                item.name
            ));
        };
        if record.kind != ToolDataKind::Cache
            || !record.cache_tag
            || record.safety.status != SafetyStatus::Safe
            || record.safety.status != item.safety_status
        {
            return Err(format!("{} is no longer a safe tagged cache", item.name));
        }
        if record.size_bytes != item.size_bytes
            || record.file_count != item.file_count
            || record.last_updated_at != item.last_updated_at
        {
            return Err(format!("{} changed since the plan was made", item.name));
        }
    }
    Ok(())
}

/// The Trash boundary, so tests do not move a real directory to the user's Trash.
pub trait ToolDataTrash {
    fn trash(&self, path: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessToolDataTrash;

impl ToolDataTrash for ProcessToolDataTrash {
    fn trash(&self, path: &str) -> Result<(), String> {
        move_to_trash(path).map_err(|error| error.to_string())
    }
}

/// Executes a tool-data plan.
///
/// Each selected directory is re-read, checked against the plan, passed through
/// the shared deletion guard, and moved to the system Trash. One failed item does
/// not stop the others.
pub fn execute_tool_data_plan(
    plan: &ToolDataPlan,
    snapshot: &ToolDataSnapshot,
    opts: &ExecuteOptions,
) -> Result<ExecutionOutcome, String> {
    execute_tool_data_plan_with(plan, snapshot, opts, &ProcessToolDataTrash)
}

/// The injectable form of [`execute_tool_data_plan`].
pub fn execute_tool_data_plan_with<T: ToolDataTrash>(
    plan: &ToolDataPlan,
    snapshot: &ToolDataSnapshot,
    opts: &ExecuteOptions,
    trash: &T,
) -> Result<ExecutionOutcome, String> {
    if !plan.blockers.is_empty() {
        return Err("the tool-data plan has blockers".to_string());
    }
    if plan.deletions.is_empty() {
        return Ok(empty_outcome());
    }
    let whitelist: Vec<PathBuf> = opts
        .whitelist
        .iter()
        .map(|rule| expand_tilde(rule))
        .collect();
    let options = ToolDataScanOptions {
        per_dir_timeout: opts.per_dir_timeout,
        recent_activity_days: opts.recent_activity_days,
        whitelist: whitelist.clone(),
        now: opts.now,
    };
    let current = scan_tool_data(Path::new(&snapshot.root), &options)?;
    let context = DeletionContext::new(PathBuf::from(&snapshot.root)).with_whitelist(whitelist);
    let mut audit = ToolDataAudit::default();

    for item in &plan.deletions {
        let Some(record) = current
            .records
            .iter()
            .find(|record| record.path == item.path)
        else {
            audit.push(
                item,
                None,
                ExecutionResult::Skipped,
                DetailCode::ToolDataNotInScan,
                &[],
            );
            continue;
        };
        if record.kind != ToolDataKind::Cache
            || !record.cache_tag
            || record.safety.status != SafetyStatus::Safe
            || record.safety.status != item.safety_status
        {
            audit.push(
                item,
                Some(record),
                ExecutionResult::Skipped,
                DetailCode::ToolDataNoLongerSafe,
                &[(
                    "reason",
                    record
                        .safety
                        .reasons
                        .iter()
                        .max_by_key(|reason| reason.severity)
                        .map_or(DetailArg::Unknown, |reason| {
                            DetailArg::Text(reason.code.as_str().to_string())
                        }),
                )],
            );
            continue;
        }
        if record.size_bytes != item.size_bytes
            || record.file_count != item.file_count
            || record.last_updated_at != item.last_updated_at
        {
            audit.push(
                item,
                Some(record),
                ExecutionResult::Skipped,
                DetailCode::ToolDataChanged,
                &[],
            );
            continue;
        }
        if validate_path_for_deletion(Path::new(&record.path), &context).is_err() {
            audit.push(
                item,
                Some(record),
                ExecutionResult::Skipped,
                DetailCode::PreconditionFailed,
                &[],
            );
            continue;
        }
        match trash.trash(&record.path) {
            Ok(()) => audit.push(
                item,
                Some(record),
                ExecutionResult::Ok,
                DetailCode::ToolDataTrashed,
                &[],
            ),
            Err(error) => audit.push(
                item,
                Some(record),
                ExecutionResult::Failed,
                DetailCode::ToolDataTrashFailed,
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

#[derive(Default)]
struct ToolDataAudit {
    entries: Vec<ResultEntry>,
    history: Vec<HistoryEntry>,
}

impl ToolDataAudit {
    fn push(
        &mut self,
        item: &ToolDataDeletion,
        record: Option<&ToolDataRecord>,
        result: ExecutionResult,
        code: DetailCode,
        args: &[(&str, DetailArg)],
    ) {
        let detail_args: std::collections::BTreeMap<String, DetailArg> = args
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect();
        let reason = record.and_then(|record| {
            record
                .safety
                .reasons
                .iter()
                .max_by_key(|reason| reason.severity)
                .map(|reason| reason.code)
        });
        self.entries.push(ResultEntry {
            action: HistoryAction::TrashMove,
            target: item.path.clone(),
            result,
            detail_code: Some(code),
            detail_args: detail_args.clone(),
            detail: None,
            size_bytes: item.size_bytes,
        });
        self.history.push(HistoryEntry {
            at: format_rfc3339(SystemTime::now()),
            action: HistoryAction::TrashMove,
            target: item.path.clone(),
            reason_code: reason,
            reason: None,
            result,
            size_bytes: item.size_bytes,
            detail_code: Some(code),
            detail_args,
            detail: None,
        });
    }
}

/// Injection points for one tool-data scan.
#[derive(Debug, Clone)]
pub struct ToolDataScanOptions {
    pub per_dir_timeout: Duration,
    pub recent_activity_days: u32,
    pub whitelist: Vec<PathBuf>,
    pub now: SystemTime,
}

impl Default for ToolDataScanOptions {
    fn default() -> Self {
        Self {
            per_dir_timeout: Duration::from_mins(5),
            recent_activity_days: crate::DEFAULT_ACTIVITY_DAYS,
            whitelist: Vec::new(),
            now: SystemTime::now(),
        }
    }
}

/// Inventories immediate child directories under a user-selected tool root.
///
/// The root itself is the scope the reader chose. This does not read above it
/// and does not guess that a directory is a cache from its name.
pub fn scan_tool_data(
    root: &Path,
    options: &ToolDataScanOptions,
) -> Result<ToolDataSnapshot, String> {
    let metadata = std::fs::symlink_metadata(root)
        .map_err(|error| format!("{} could not be read: {error}", host_path(root)))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", host_path(root)));
    }
    let entries = std::fs::read_dir(root)
        .map_err(|error| format!("{} could not be listed: {error}", host_path(root)))?;
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let mut excluded = 0u32;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_protected_name(name) {
            excluded = excluded.saturating_add(1);
            continue;
        }
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            warnings.push(format!("{} could not be inspected", host_path(&path)));
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            continue;
        }
        let cache_tag = has_cache_tag(&path);
        let measurement = measure_dir(&path, options.per_dir_timeout);
        if measurement.vanished {
            continue;
        }
        if measurement.bytes.is_none() {
            warnings.push(format!(
                "size measurement of {} did not complete; its size is unknown",
                host_path(&path)
            ));
        }
        let mut reasons = Vec::new();
        if let Some(rule) = whitelist_hit(&path, &options.whitelist) {
            reasons.push(Reason::blocking(
                ReasonCode::AfWhitelisted,
                "protected by a whitelist rule",
                format!("matches the whitelist rule {}", host_path(&rule)),
            ));
        }
        if cache_tag {
            reasons.push(Reason::safe(
                ReasonCode::AfRebuildable,
                "tagged cache directory",
                "CACHEDIR.TAG is present; the owning tool declared this tree disposable",
            ));
        } else {
            reasons.push(Reason::review(
                ReasonCode::AfUnknownCache,
                "not a proven cache",
                "no valid CACHEDIR.TAG signature is present; this remains a read-only inventory row",
            ));
        }
        if measurement.bytes.is_none() {
            reasons.push(Reason::review(
                ReasonCode::AfCannotVerify,
                "could not complete the check",
                "the size measurement did not complete",
            ));
        }
        if let Some(newest) = measurement.newest {
            let age = elapsed_days(options.now, newest);
            if age <= u64::from(options.recent_activity_days) {
                reasons.push(Reason::review(
                    ReasonCode::AfRecentActivity,
                    "changed recently",
                    format!("last activity: {}", humanize_days(age)),
                ));
            }
        }
        records.push(ToolDataRecord {
            path: host_path(&path),
            name: name.to_string(),
            kind: if cache_tag {
                ToolDataKind::Cache
            } else {
                ToolDataKind::Unknown
            },
            size_bytes: measurement.bytes,
            file_count: measurement.files,
            last_updated_at: measurement.newest.map(format_rfc3339),
            cache_tag,
            safety: SafetyAssessment::from_reasons(reasons),
        });
    }
    records.sort_by(|left, right| {
        right
            .size_bytes
            .unwrap_or(0)
            .cmp(&left.size_bytes.unwrap_or(0))
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(ToolDataSnapshot {
        schema_version: TOOL_DATA_SCHEMA_VERSION,
        surface: SurfaceId::ToolData,
        root: host_path(root),
        scanned_at: format_rfc3339(SystemTime::now()),
        records,
        warnings,
        excluded,
    })
}

/// The first line of a standard `CACHEDIR.TAG` file. A file with the right name
/// but a different signature is not evidence: the owning tool never declared the
/// tree disposable.
const CACHEDIR_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

fn has_cache_tag(path: &Path) -> bool {
    std::fs::read_to_string(path.join("CACHEDIR.TAG")).is_ok_and(|text| {
        text.lines()
            .next()
            .is_some_and(|line| line.trim_end() == CACHEDIR_SIGNATURE)
    })
}

/// Names that identify user state rather than a cache. This list is deliberately
/// short and generic; it is a protection boundary, not a vendor layout.
fn is_protected_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "session"
            | "sessions"
            | "transcript"
            | "transcripts"
            | "memory"
            | "memories"
            | "evidence"
            | "credentials"
            | "secrets"
            | "auth"
            | "logs"
            | "history"
    )
}

/// The surface descriptor for a caller that wants to display the boundary.
pub fn surface_is_read_only() -> bool {
    crate::surface::SURFACES
        .iter()
        .find(|surface| surface.id == SurfaceId::ToolData)
        .is_some_and(|surface| surface.read_only)
}

#[cfg(test)]
mod tests {
    use super::{
        execute_tool_data_plan_with, plan_tool_data, scan_tool_data, ToolDataKind,
        ToolDataScanOptions, ToolDataTrash,
    };
    use crate::cleanup::ExecuteOptions;
    use crate::reason::SafetyStatus;
    use std::cell::RefCell;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    fn options() -> ToolDataScanOptions {
        ToolDataScanOptions {
            per_dir_timeout: Duration::from_secs(5),
            recent_activity_days: 3,
            whitelist: Vec::new(),
            now: SystemTime::now(),
        }
    }

    fn execute_options() -> ExecuteOptions {
        ExecuteOptions {
            log_path: None,
            ..ExecuteOptions::default()
        }
    }

    #[derive(Default)]
    struct FakeTrash {
        calls: RefCell<Vec<String>>,
    }

    impl ToolDataTrash for FakeTrash {
        fn trash(&self, path: &str) -> Result<(), String> {
            self.calls.borrow_mut().push(path.to_string());
            Ok(())
        }
    }

    fn tagged_cache(root: &TempDir, name: &str) -> std::path::PathBuf {
        let cache = root.path().join(name);
        std::fs::create_dir_all(&cache).expect("cache");
        std::fs::write(
            cache.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .expect("tag");
        std::fs::write(cache.join("payload"), b"cache bytes").expect("payload");
        crate::testing::backdate_tree(&cache, 10);
        cache
    }

    #[test]
    fn only_a_safe_tagged_cache_builds_a_deletion() {
        let root = TempDir::new().expect("temp");
        let cache = tagged_cache(&root, "cache");
        let unknown = root.path().join("mystery");
        std::fs::create_dir_all(&unknown).expect("unknown");
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        let plan = plan_tool_data(
            &snapshot,
            &[cache.display().to_string(), unknown.display().to_string()],
        );
        assert_eq!(plan.deletions.len(), 1);
        assert_eq!(plan.blockers.len(), 1);
        assert_eq!(plan.deletions[0].safety_status, SafetyStatus::Safe);
    }

    #[test]
    fn a_changed_cache_is_not_trashed_from_a_stale_plan() {
        let root = TempDir::new().expect("temp");
        let cache = tagged_cache(&root, "cache");
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        let plan = plan_tool_data(&snapshot, &[cache.display().to_string()]);
        std::fs::write(cache.join("grew"), b"more bytes").expect("change");
        let trash = FakeTrash::default();
        let outcome =
            execute_tool_data_plan_with(&plan, &snapshot, &execute_options(), &trash).expect("run");
        assert!(trash.calls.borrow().is_empty());
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Skipped);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::ToolDataNoLongerSafe)
        );
    }

    #[test]
    fn a_plan_that_claims_review_is_not_trashed() {
        let root = TempDir::new().expect("temp");
        let cache = tagged_cache(&root, "cache");
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        let mut plan = plan_tool_data(&snapshot, &[cache.display().to_string()]);
        plan.deletions[0].safety_status = SafetyStatus::Review;
        let trash = FakeTrash::default();
        let outcome =
            execute_tool_data_plan_with(&plan, &snapshot, &execute_options(), &trash).expect("run");
        assert!(trash.calls.borrow().is_empty());
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Skipped);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::ToolDataNoLongerSafe)
        );
    }

    #[test]
    fn a_tagged_cache_is_trashed_only_after_the_recheck() {
        let root = TempDir::new().expect("temp");
        let cache = tagged_cache(&root, "cache");
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        let plan = plan_tool_data(&snapshot, &[cache.display().to_string()]);
        let trash = FakeTrash::default();
        let outcome =
            execute_tool_data_plan_with(&plan, &snapshot, &execute_options(), &trash).expect("run");
        assert_eq!(trash.calls.borrow().len(), 1);
        assert_eq!(outcome.entries[0].result, crate::ExecutionResult::Ok);
        assert_eq!(
            outcome.entries[0].detail_code,
            Some(crate::DetailCode::ToolDataTrashed)
        );
    }

    #[test]
    fn a_tagged_child_is_a_cache_and_an_untagged_child_is_unknown() {
        let root = TempDir::new().expect("temp");
        let cache = root.path().join("build-cache");
        let unknown = root.path().join("mystery");
        std::fs::create_dir_all(&cache).expect("cache");
        std::fs::create_dir_all(&unknown).expect("unknown");
        std::fs::write(
            cache.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .expect("tag");
        std::fs::write(cache.join("payload"), b"cache bytes").expect("payload");
        std::fs::write(unknown.join("payload"), b"unknown bytes").expect("payload");
        crate::testing::backdate_tree(&cache, 10);
        crate::testing::backdate_tree(&unknown, 10);

        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        assert_eq!(snapshot.surface, crate::surface::SurfaceId::ToolData);
        let cache_record = snapshot
            .records
            .iter()
            .find(|record| record.name == "build-cache")
            .expect("cache record");
        assert_eq!(cache_record.kind, ToolDataKind::Cache);
        assert_eq!(cache_record.safety.status, SafetyStatus::Safe);
        let unknown_record = snapshot
            .records
            .iter()
            .find(|record| record.name == "mystery")
            .expect("unknown record");
        assert_eq!(unknown_record.kind, ToolDataKind::Unknown);
        assert_eq!(unknown_record.safety.status, SafetyStatus::Review);
    }

    #[test]
    fn session_and_evidence_directories_are_not_records() {
        let root = TempDir::new().expect("temp");
        for name in [
            "sessions",
            "transcripts",
            "memory",
            "credentials",
            "evidence",
        ] {
            std::fs::create_dir_all(root.path().join(name)).expect("protected");
        }
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        assert_eq!(snapshot.records, Vec::new());
        assert_eq!(snapshot.excluded, 5);
    }

    #[test]
    fn a_file_named_cachedir_tag_with_the_wrong_signature_is_not_a_cache() {
        let root = TempDir::new().expect("temp");
        let not_a_cache = root.path().join("looks-like-a-cache");
        std::fs::create_dir_all(&not_a_cache).expect("directory");
        std::fs::write(not_a_cache.join("CACHEDIR.TAG"), "not the standard tag\n").expect("tag");
        let snapshot = scan_tool_data(root.path(), &options()).expect("scan");
        let record = snapshot
            .records
            .iter()
            .find(|record| record.name == "looks-like-a-cache")
            .expect("record");
        assert!(!record.cache_tag);
        assert_eq!(record.kind, ToolDataKind::Unknown);
        assert_eq!(record.safety.status, SafetyStatus::Review);
    }

    #[test]
    fn the_tool_data_surface_has_a_narrow_cleanup_path() {
        assert!(!super::surface_is_read_only());
    }
}
