//! Builds a `CleanupPlan` from a project snapshot.
//!
//! This mirrors the selection and plan rules of the desktop interface (D12,
//! D13): Safe items are selected by default, Review items only on an explicit
//! selection, Unsafe items never; whitelist hits stay out of both channels and
//! become blockers; bundled artifacts are not counted twice in the reclaimable
//! total. The safety verdicts themselves are always the ones the core produced.
//!
//! The acknowledgement gate is slightly more conservative than the desktop
//! count: the executor deletes a bundled artifact on its own when its owning
//! worktree is skipped or fails, so a bundled artifact also counts as a
//! possible operation for D13.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use thiserror::Error;
use worktree_core::path::{expand_tilde, whitelist_hit};
use worktree_core::{
    CleanupPlan, PlanItemKind, ProjectSnapshot, SafetyAssessment, SafetyStatus, TrashMoveItem,
    WorktreeRemovalItem,
};

/// High-risk confirmation thresholds (D13), matching the desktop interface.
pub const ACK_COUNT_THRESHOLD: usize = 5;
pub const ACK_SIZE_THRESHOLD_BYTES: u64 = 10 * 1024 * 1024 * 1024;

/// What the plan should select.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Every Safe worktree and every Safe artifact at or above the size
    /// threshold, matching the default selection of the desktop app.
    DefaultSafe,
    /// Only the listed worktree and artifact paths. Review items are allowed
    /// because selecting one is the explicit confirmation; Unsafe items are
    /// refused.
    Explicit(Vec<String>),
}

/// Why a plan could not be built.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PlanError {
    #[error("no worktree or artifact in the snapshot matches: {0}")]
    UnknownPath(String),
    #[error("refusing to select {path}: Unsafe ({reasons})")]
    UnsafePath { path: String, reasons: String },
}

/// Builds a cleanup plan for one snapshot.
pub fn build_plan(
    snapshot: &ProjectSnapshot,
    selection: &Selection,
    min_artifact_bytes: u64,
    whitelist_rules: &[String],
) -> Result<CleanupPlan, PlanError> {
    let rules: Vec<PathBuf> = whitelist_rules
        .iter()
        .map(|rule| expand_tilde(rule))
        .collect();
    let mut selected_worktrees: BTreeSet<String> = BTreeSet::new();
    let mut selected_artifacts: BTreeSet<String> = BTreeSet::new();

    match selection {
        Selection::DefaultSafe => {
            for record in &snapshot.worktrees {
                if record.safety.status == SafetyStatus::Safe {
                    selected_worktrees.insert(record.path.clone());
                }
            }
            for record in &snapshot.artifacts {
                let measured = record
                    .size_bytes
                    .is_none_or(|size| size >= min_artifact_bytes);
                let bundled = record
                    .worktree_path
                    .as_ref()
                    .is_some_and(|owner| selected_worktrees.contains(owner));
                if record.safety.status == SafetyStatus::Safe && measured && !bundled {
                    selected_artifacts.insert(record.path.clone());
                }
            }
        }
        Selection::Explicit(paths) => {
            for requested in paths {
                let wanted = Path::new(requested);
                if let Some(record) = snapshot
                    .worktrees
                    .iter()
                    .find(|record| Path::new(&record.path) == wanted)
                {
                    ensure_not_unsafe(&record.path, &record.safety)?;
                    selected_worktrees.insert(record.path.clone());
                } else if let Some(record) = snapshot
                    .artifacts
                    .iter()
                    .find(|record| Path::new(&record.path) == wanted)
                {
                    ensure_not_unsafe(&record.path, &record.safety)?;
                    selected_artifacts.insert(record.path.clone());
                } else {
                    return Err(PlanError::UnknownPath(requested.clone()));
                }
            }
        }
    }

    let mut worktree_removals: Vec<WorktreeRemovalItem> = snapshot
        .worktrees
        .iter()
        .filter(|record| selected_worktrees.contains(&record.path))
        .map(|record| {
            let needs_force = !record.is_prunable && record.untracked_files > 0;
            let command = if record.is_prunable {
                "git worktree prune".to_string()
            } else {
                let force = if needs_force { " --force" } else { "" };
                format!("git worktree remove{force} -- \"{}\"", record.path)
            };
            WorktreeRemovalItem {
                kind: PlanItemKind::Worktree,
                path: record.path.clone(),
                branch: record.branch.clone(),
                command,
                force: needs_force,
                untracked_files: record.untracked_file_list.clone(),
                size_bytes: record.size_bytes,
            }
        })
        .collect();

    let mut trash_moves: Vec<TrashMoveItem> = snapshot
        .artifacts
        .iter()
        .filter(|record| selected_artifacts.contains(&record.path))
        .map(|record| TrashMoveItem {
            kind: PlanItemKind::Artifact,
            path: record.path.clone(),
            artifact_kind: record.kind.clone(),
            size_bytes: record.size_bytes,
            file_count: record.file_count,
            bundled_with_worktree: record
                .worktree_path
                .as_ref()
                .filter(|owner| selected_worktrees.contains(*owner))
                .cloned(),
        })
        .collect();

    let mut blocked: BTreeSet<String> = BTreeSet::new();
    for item in &worktree_removals {
        if whitelist_hit(Path::new(&item.path), &rules).is_some() {
            blocked.insert(item.path.clone());
        }
    }
    for item in &trash_moves {
        if whitelist_hit(Path::new(&item.path), &rules).is_some() {
            blocked.insert(item.path.clone());
        }
    }
    worktree_removals.retain(|item| !blocked.contains(&item.path));
    trash_moves.retain(|item| !blocked.contains(&item.path));

    worktree_removals.sort_by(|left, right| {
        compare_size_then_path(left.size_bytes, right.size_bytes, &left.path, &right.path)
    });
    trash_moves.sort_by(|left, right| {
        compare_size_then_path(left.size_bytes, right.size_bytes, &left.path, &right.path)
    });

    let excluded_unsafe = snapshot
        .worktrees
        .iter()
        .filter(|record| record.safety.status == SafetyStatus::Unsafe)
        .count()
        + snapshot
            .artifacts
            .iter()
            .filter(|record| record.safety.status == SafetyStatus::Unsafe)
            .count();

    let independent_moves: Vec<&TrashMoveItem> = trash_moves
        .iter()
        .filter(|item| item.bundled_with_worktree.is_none())
        .collect();
    let total_bytes = worktree_removals
        .iter()
        .map(|item| item.size_bytes.unwrap_or(0))
        .sum::<u64>()
        + independent_moves
            .iter()
            .map(|item| item.size_bytes.unwrap_or(0))
            .sum::<u64>();
    let total_bytes_unknown = u32::try_from(
        worktree_removals
            .iter()
            .filter(|item| item.size_bytes.is_none())
            .count()
            + independent_moves
                .iter()
                .filter(|item| item.size_bytes.is_none())
                .count(),
    )
    .unwrap_or(u32::MAX);

    let ack_reasons = acknowledgement_reasons(
        &worktree_removals,
        &trash_moves,
        total_bytes,
        total_bytes_unknown,
    );
    let blockers: Vec<String> = blocked
        .into_iter()
        .map(|path| format!("Protected path: {path}"))
        .collect();

    Ok(CleanupPlan {
        worktree_removals,
        trash_moves,
        excluded_unsafe: u32::try_from(excluded_unsafe).unwrap_or(u32::MAX),
        total_bytes,
        total_bytes_unknown,
        blockers,
        ack_reasons,
    })
}

/// The acknowledgement reasons the plan fields themselves require.
///
/// A plan exported by the desktop app carries its own (localized) list. This
/// recomputes the same conditions from the item fields, so a plan handed to the
/// CLI without that list still cannot skip the confirmation gate. Bundled
/// artifacts are included in the count because the executor falls back to
/// deleting them independently if their owning worktree does not run.
pub fn acknowledgement_reasons(
    worktree_removals: &[WorktreeRemovalItem],
    trash_moves: &[TrashMoveItem],
    total_bytes: u64,
    total_bytes_unknown: u32,
) -> Vec<String> {
    let forced = worktree_removals.iter().filter(|item| item.force).count();
    let possible_operations = worktree_removals.len() + trash_moves.len();
    ack_reasons_from_counts(
        forced,
        possible_operations,
        total_bytes,
        total_bytes_unknown,
    )
}

fn ack_reasons_from_counts(
    forced: usize,
    independent: usize,
    total_bytes: u64,
    total_bytes_unknown: u32,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if forced > 0 {
        reasons.push(format!(
            "includes {forced} {} with untracked files; those files will be deleted too",
            plural(forced, "worktree", "worktrees")
        ));
    }
    if independent >= ACK_COUNT_THRESHOLD {
        reasons.push(format!(
            "this run can process {independent} {}",
            plural(independent, "item", "items")
        ));
    }
    if total_bytes_unknown > 0 {
        reasons.push(format!(
            "includes {total_bytes_unknown} {} of unknown size; the total is a minimum",
            plural(
                usize::try_from(total_bytes_unknown).unwrap_or(usize::MAX),
                "item",
                "items"
            )
        ));
    }
    if total_bytes > ACK_SIZE_THRESHOLD_BYTES {
        reasons.push("a single run can reclaim more than 10 GB".to_string());
    }
    reasons
}

/// Whether a plan needs `--acknowledge` before execution.
///
/// The counts are recomputed from the snapshot the executor will re-check
/// against, not only read from the plan: a plan whose `force`, `total_bytes` or
/// `ack_reasons` fields disagree with the snapshot still cannot skip D13. The
/// plan's own (possibly localized) `ack_reasons` are kept alongside.
pub fn plan_requires_acknowledgement(
    plan: &CleanupPlan,
    snapshot: &ProjectSnapshot,
) -> Vec<String> {
    let mut reasons = plan.ack_reasons.clone();
    let planned_worktrees: BTreeSet<&str> = plan
        .worktree_removals
        .iter()
        .filter(|item| {
            snapshot
                .worktrees
                .iter()
                .any(|record| Path::new(&record.path) == Path::new(&item.path))
        })
        .map(|item| item.path.as_str())
        .collect();

    let mut forced = 0usize;
    let mut independent = 0usize;
    let mut total_bytes = 0u64;
    let mut unknown = 0usize;
    for item in &plan.worktree_removals {
        let record = snapshot
            .worktrees
            .iter()
            .find(|record| Path::new(&record.path) == Path::new(&item.path));
        if item.force
            || record.is_some_and(|record| !record.is_prunable && record.untracked_files > 0)
        {
            forced += 1;
        }
        independent += 1;
        match record.and_then(|record| record.size_bytes) {
            Some(size) => total_bytes = total_bytes.saturating_add(size),
            None => unknown += 1,
        }
    }
    for item in &plan.trash_moves {
        // The owner's removal is never guaranteed: the executor re-checks it and
        // deletes a bundled artifact on its own if the owner was skipped or
        // failed. Count this as a possible operation; only its size is omitted
        // when the owner's worktree size already contains it.
        independent += 1;
        if item
            .bundled_with_worktree
            .as_deref()
            .is_some_and(|owner| planned_worktrees.contains(owner))
        {
            continue;
        }
        let record = snapshot
            .artifacts
            .iter()
            .find(|record| Path::new(&record.path) == Path::new(&item.path));
        match record.and_then(|record| record.size_bytes) {
            Some(size) => total_bytes = total_bytes.saturating_add(size),
            None => unknown += 1,
        }
    }
    let unknown = u32::try_from(unknown).unwrap_or(u32::MAX);
    for reason in ack_reasons_from_counts(forced, independent, total_bytes, unknown) {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    reasons
}

fn ensure_not_unsafe(path: &str, safety: &SafetyAssessment) -> Result<(), PlanError> {
    if safety.status != SafetyStatus::Unsafe {
        return Ok(());
    }
    let codes: Vec<&str> = safety
        .reasons
        .iter()
        .filter(|reason| reason.severity == SafetyStatus::Unsafe)
        .map(|reason| reason.code.as_str())
        .collect();
    let reasons = if codes.is_empty() {
        "unsafe".to_string()
    } else {
        codes.join(", ")
    };
    Err(PlanError::UnsafePath {
        path: path.to_string(),
        reasons,
    })
}

const fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

/// Size descending, unknown sizes last, then path ascending.
fn compare_size_then_path(
    left_size: Option<u64>,
    right_size: Option<u64>,
    left_path: &str,
    right_path: &str,
) -> Ordering {
    let size_order = match (left_size, right_size) {
        (Some(left), Some(right)) => right.cmp(&left),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    size_order.then_with(|| left_path.cmp(right_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use worktree_core::{
        ArtifactRecord, CloneRetirement, HygieneReport, Reason, ReasonCode, WorktreeRecord,
        SNAPSHOT_SCHEMA_VERSION,
    };

    fn safe() -> SafetyAssessment {
        SafetyAssessment {
            status: SafetyStatus::Safe,
            reasons: vec![Reason::safe(ReasonCode::WtClean, "clean", "fixture")],
        }
    }

    fn review() -> SafetyAssessment {
        SafetyAssessment {
            status: SafetyStatus::Review,
            reasons: vec![Reason::review(
                ReasonCode::WtUnmerged,
                "unmerged",
                "fixture",
            )],
        }
    }

    fn unsafe_assessment() -> SafetyAssessment {
        SafetyAssessment {
            status: SafetyStatus::Unsafe,
            reasons: vec![Reason::blocking(ReasonCode::WtDirty, "dirty", "fixture")],
        }
    }

    fn worktree(path: &str, status: SafetyStatus, size: Option<u64>) -> WorktreeRecord {
        let safety = match status {
            SafetyStatus::Safe => safe(),
            SafetyStatus::Review => review(),
            SafetyStatus::Unsafe => unsafe_assessment(),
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

    fn artifact(
        path: &str,
        status: SafetyStatus,
        size: Option<u64>,
        owner: Option<&str>,
    ) -> ArtifactRecord {
        let safety = match status {
            SafetyStatus::Safe => safe(),
            SafetyStatus::Review => review(),
            SafetyStatus::Unsafe => unsafe_assessment(),
        };
        ArtifactRecord {
            path: path.to_string(),
            kind: "node_modules".to_string(),
            ecosystem: "node".to_string(),
            project_root: "/repo".to_string(),
            worktree_path: owner.map(ToString::to_string),
            size_bytes: size,
            file_count: 3,
            last_updated_at: None,
            git_ignored: Some(true),
            git_tracked: Some(false),
            is_symlink: false,
            symlink_target: None,
            safety,
        }
    }

    fn snapshot(worktrees: Vec<WorktreeRecord>, artifacts: Vec<ArtifactRecord>) -> ProjectSnapshot {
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

    const MB: u64 = 1024 * 1024;

    #[test]
    fn default_selection_takes_safe_items_and_drops_bundled_and_small_artifacts() {
        let snapshot = snapshot(
            vec![
                worktree("/repo-wt", SafetyStatus::Safe, Some(50 * MB)),
                worktree("/repo-review", SafetyStatus::Review, Some(10 * MB)),
                worktree("/repo-dirty", SafetyStatus::Unsafe, Some(10 * MB)),
            ],
            vec![
                artifact(
                    "/repo-wt/node_modules",
                    SafetyStatus::Safe,
                    Some(100 * MB),
                    Some("/repo-wt"),
                ),
                artifact("/repo-misc", SafetyStatus::Safe, Some(20 * MB), None),
                artifact("/repo-small", SafetyStatus::Safe, Some(MB), None),
                artifact("/repo-unknown", SafetyStatus::Safe, None, None),
                artifact("/repo-review", SafetyStatus::Review, Some(20 * MB), None),
            ],
        );

        let plan = build_plan(&snapshot, &Selection::DefaultSafe, 10 * MB, &[]).unwrap();
        assert_eq!(plan.worktree_removals.len(), 1);
        assert_eq!(plan.worktree_removals[0].path, "/repo-wt");
        assert_eq!(
            plan.worktree_removals[0].command,
            "git worktree remove -- \"/repo-wt\""
        );
        let moved: Vec<&str> = plan
            .trash_moves
            .iter()
            .map(|item| item.path.as_str())
            .collect();
        assert_eq!(moved, vec!["/repo-misc", "/repo-unknown"]);
        assert_eq!(plan.total_bytes, 50 * MB + 20 * MB);
        assert_eq!(plan.total_bytes_unknown, 1);
        assert_eq!(plan.excluded_unsafe, 1);
        assert_eq!(
            plan.ack_reasons.len(),
            1,
            "unknown size requires confirmation"
        );
    }

    #[test]
    fn explicit_selection_allows_review_and_refuses_unsafe() {
        let snapshot = snapshot(
            vec![
                worktree("/repo-wt", SafetyStatus::Review, Some(5 * MB)),
                worktree("/repo-dirty", SafetyStatus::Unsafe, None),
            ],
            vec![],
        );
        let plan = build_plan(
            &snapshot,
            &Selection::Explicit(vec!["/repo-wt".to_string()]),
            10 * MB,
            &[],
        )
        .unwrap();
        assert_eq!(plan.worktree_removals.len(), 1);
        assert_eq!(plan.worktree_removals[0].path, "/repo-wt");

        let refused = build_plan(
            &snapshot,
            &Selection::Explicit(vec!["/repo-dirty".to_string()]),
            10 * MB,
            &[],
        );
        assert!(matches!(refused, Err(PlanError::UnsafePath { .. })));

        let missing = build_plan(
            &snapshot,
            &Selection::Explicit(vec!["/missing".to_string()]),
            10 * MB,
            &[],
        );
        assert!(matches!(missing, Err(PlanError::UnknownPath(_))));
    }

    #[test]
    fn explicit_selection_marks_an_artifact_bundled_with_its_selected_worktree() {
        let snapshot = snapshot(
            vec![worktree("/repo-wt", SafetyStatus::Safe, Some(5 * MB))],
            vec![artifact(
                "/repo-wt/node_modules",
                SafetyStatus::Safe,
                Some(20 * MB),
                Some("/repo-wt"),
            )],
        );
        let plan = build_plan(
            &snapshot,
            &Selection::Explicit(vec![
                "/repo-wt".to_string(),
                "/repo-wt/node_modules".to_string(),
            ]),
            10 * MB,
            &[],
        )
        .unwrap();
        assert_eq!(
            plan.trash_moves[0].bundled_with_worktree.as_deref(),
            Some("/repo-wt")
        );
        // The bundled artifact is not counted a second time.
        assert_eq!(plan.total_bytes, 5 * MB);
        assert!(plan.ack_reasons.is_empty());
    }

    #[test]
    fn whitelisted_items_become_blockers_and_leave_the_channels() {
        let snapshot = snapshot(
            vec![worktree("/keep/wt", SafetyStatus::Safe, Some(5 * MB))],
            vec![artifact(
                "/repo/dist",
                SafetyStatus::Safe,
                Some(20 * MB),
                None,
            )],
        );
        let plan = build_plan(
            &snapshot,
            &Selection::DefaultSafe,
            10 * MB,
            &["/keep".to_string()],
        )
        .unwrap();
        assert_eq!(plan.blockers, vec!["Protected path: /keep/wt".to_string()]);
        assert!(plan.worktree_removals.is_empty());
        assert_eq!(plan.trash_moves.len(), 1);
        assert_eq!(plan.total_bytes, 20 * MB);
    }

    #[test]
    fn five_items_and_large_totals_require_acknowledgement() {
        let artifacts: Vec<ArtifactRecord> = (0..5)
            .map(|index| {
                artifact(
                    &format!("/repo/a{index}"),
                    SafetyStatus::Safe,
                    Some(3 * 1024 * MB),
                    None,
                )
            })
            .collect();
        let plan = build_plan(
            &snapshot(vec![], artifacts),
            &Selection::DefaultSafe,
            0,
            &[],
        )
        .unwrap();
        assert!(plan
            .ack_reasons
            .iter()
            .any(|reason| reason.contains("5 items")));
        assert!(plan
            .ack_reasons
            .iter()
            .any(|reason| reason.contains("10 GB")));
    }

    #[test]
    fn strong_plan_acknowledges_forced_worktrees() {
        let mut record = worktree("/repo-wt", SafetyStatus::Safe, Some(5 * MB));
        record.untracked_files = 2;
        record.untracked_file_list = vec!["notes.md".to_string(), "scratch.txt".to_string()];
        let plan = build_plan(
            &snapshot(vec![record], vec![]),
            &Selection::DefaultSafe,
            0,
            &[],
        )
        .unwrap();
        assert!(plan.worktree_removals[0].force);
        assert_eq!(plan.worktree_removals[0].untracked_files.len(), 2);
        assert!(plan.ack_reasons[0].contains("untracked files"));
    }

    #[test]
    fn bundled_artifacts_count_toward_the_acknowledgement_gate() {
        let worktrees = (0..4)
            .map(|index| {
                worktree(
                    &format!("/repo-wt{index}"),
                    SafetyStatus::Safe,
                    Some(5 * MB),
                )
            })
            .collect();
        let project = snapshot(
            worktrees,
            vec![artifact(
                "/repo-wt0/node_modules",
                SafetyStatus::Safe,
                Some(200 * MB),
                Some("/repo-wt0"),
            )],
        );
        let mut selected: Vec<String> = (0..4).map(|index| format!("/repo-wt{index}")).collect();
        selected.push("/repo-wt0/node_modules".to_string());
        let mut plan = build_plan(&project, &Selection::Explicit(selected), 10 * MB, &[]).unwrap();
        assert_eq!(plan.worktree_removals.len(), 4);
        assert_eq!(plan.trash_moves.len(), 1);
        assert_eq!(
            plan.trash_moves[0].bundled_with_worktree.as_deref(),
            Some("/repo-wt0")
        );
        assert!(
            plan.ack_reasons
                .iter()
                .any(|reason| reason.contains("5 items")),
            "{:?}",
            plan.ack_reasons
        );

        // If the owning worktree is skipped, the executor deletes the bundled
        // artifact on its own, so a stripped plan still needs acknowledgement.
        plan.ack_reasons.clear();
        let reasons = plan_requires_acknowledgement(&plan, &project);
        assert!(
            reasons.iter().any(|reason| reason.contains("5 items")),
            "{reasons:?}"
        );
    }

    #[test]
    fn acknowledgement_is_recomputed_from_the_snapshot_not_only_the_plan_fields() {
        let mut record = worktree("/repo-wt", SafetyStatus::Safe, Some(20 * MB));
        record.untracked_files = 1;
        let snapshot = snapshot(
            vec![record],
            vec![artifact(
                "/repo/big",
                SafetyStatus::Safe,
                Some(11 * 1024 * MB),
                None,
            )],
        );
        let mut plan = build_plan(&snapshot, &Selection::DefaultSafe, 0, &[]).unwrap();
        // Simulate a plan whose safety-relevant fields were altered to look
        // harmless: the snapshot still says a forced worktree and a large run.
        plan.worktree_removals[0].force = false;
        plan.worktree_removals[0].untracked_files.clear();
        plan.ack_reasons.clear();
        plan.total_bytes = 0;
        plan.total_bytes_unknown = 0;

        let reasons = plan_requires_acknowledgement(&plan, &snapshot);
        assert!(reasons
            .iter()
            .any(|reason| reason.contains("untracked files")));
        assert!(reasons.iter().any(|reason| reason.contains("10 GB")));
    }
}
