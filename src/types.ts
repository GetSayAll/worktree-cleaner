import { messages } from "./i18n";
import type { LocaleChoice } from "./i18n";

export type SafetyStatus = "Safe" | "Review" | "Unsafe";

export type ReasonCode =
  | "wt.main"
  | "wt.locked"
  | "wt.dirty"
  | "wt.unpushed"
  | "wt.unpushed_branch"
  | "wt.detached"
  | "wt.no_upstream"
  | "wt.unmerged"
  | "wt.absorbed"
  | "wt.absorbed_content_changed"
  | "wt.untracked"
  | "wt.credentials"
  | "wt.reproducible_checkout"
  | "wt.reclaimable_clean"
  | "wt.stash"
  | "wt.recent_activity"
  | "wt.agent_active"
  | "wt.cannot_verify"
  | "wt.whitelisted"
  | "wt.prunable"
  | "wt.merged"
  | "wt.clean"
  | "af.git_tracked"
  | "af.nested_git"
  | "af.authored_content"
  | "af.credentials"
  | "af.symlink_outside"
  | "af.whitelisted"
  | "af.recent_activity"
  | "af.cannot_verify"
  | "af.empty"
  | "af.git_ignored"
  | "af.rebuildable"
  | "af.unknown_cache"
  | "sim.rebuildable"
  | "sim.unavailable"
  | "sim.internal"
  | "sim.in_use"
  | "sim.devices_present"
  | "sim.device_data"
  | "sim.recent_activity"
  | "sim.unknown_age"
  | "sim.whitelisted"
  | "sim.cannot_verify"
  | "dk.stopped"
  | "dk.running"
  | "cl.eligible"
  | "cl.not_ready"
  | "cl.stash"
  | "cl.no_upstream";

export interface Reason {
  code: ReasonCode;
  severity: SafetyStatus;
  text: string;
  /** Verifiable evidence: a concrete command, file count, or path. Must not be empty. */
  evidence: string;
}

export interface SafetyAssessment {
  status: SafetyStatus;
  reasons: Reason[];
}

export interface WorktreeRecord {
  path: string;
  branch: string | null;
  head: string | null;
  is_main: boolean;
  is_detached: boolean;
  is_locked: boolean;
  is_prunable: boolean;
  dirty_files: number;
  untracked_files: number;
  untracked_file_list: string[];
  ahead: number;
  behind: number;
  has_upstream: boolean;
  merged_into_default: boolean | null;
  /**
   * The files this branch changed hold the same content in the default branch,
   * though the commits are not ancestors of it — the squash-merge answer.
   * Separate from `merged_into_default` because the two are different facts;
   * `false` means "not established", never "known not to be". A difference in
   * the touched files is `wt.unmerged` at `Review`, never `Safe`.
   */
  absorbed_into_default: boolean;
  stash_count: number;
  last_updated_at: string | null;
  agent: string | null;
  /** Logical file bytes, not physical allocation. `null` = unmeasurable (no permission / timeout); must stay distinguishable from 0. */
  size_bytes: number | null;
  safety: SafetyAssessment;
}

export interface ArtifactRecord {
  path: string;
  kind: string;
  ecosystem: string;
  project_root: string;
  worktree_path: string | null;
  /** Logical file bytes, not physical allocation. */
  size_bytes: number | null;
  file_count: number;
  last_updated_at: string | null;
  git_ignored: boolean | null;
  git_tracked: boolean | null;
  is_symlink: boolean;
  symlink_target: string | null;
  safety: SafetyAssessment;
}

/**
 * One Git repository found below a workspace root, or an independent sibling
 * clone with the same origin. Discovery is a launcher, not a cleanup model:
 * selecting a repository starts the ordinary project scan.
 */
export interface WorkspaceRepository {
  path: string;
  name: string;
  /** Number of worktrees Git reported, or `null` when it could not answer. */
  worktree_count: number | null;
}

/** Mirrors `WorkspaceSnapshot` in crates/worktree-core/src/lib.rs. */
export interface WorkspaceSnapshot {
  schema_version: number;
  root: string;
  scanned_at: string;
  repositories: WorkspaceRepository[];
  warnings: string[];
}

/**
 * The read-only system-cache inventory. It is deliberately separate from
 * `ProjectSnapshot`: cache directories have no Git history, and a project plan
 * must not act on them by accident.
 */
export interface CacheSnapshot {
  schema_version: number;
  scanned_at: string;
  records: ArtifactRecord[];
  warnings: string[];
}

/**
 * A read-only inventory of build roots marked by `CACHEDIR.TAG` below one
 * folder the reader selected. It is separate from both the project snapshot and
 * the known system-cache roots.
 */
export interface GeneratedCacheSnapshot {
  schema_version: number;
  root: string;
  scanned_at: string;
  records: ArtifactRecord[];
  warnings: string[];
}

/** One simulator runtime or device. Mirrors `SimulatorRecord` in the Rust core. */
export interface SimulatorRecord {
  kind: "runtime" | "device";
  identifier: string;
  name: string;
  platform: string;
  version: string;
  state: string;
  path: string;
  size_bytes: number | null;
  last_used_at: string | null;
  associated_devices: number;
  is_booted: boolean;
  is_available: boolean;
  safety: SafetyAssessment;
}

/** The read-only simulator inventory. Mirrors `SimulatorSnapshot`. */
export interface SimulatorSnapshot {
  schema_version: number;
  surface: "simulators";
  supported: boolean;
  scanned_at: string;
  records: SimulatorRecord[];
  warnings: string[];
}

/** One native simulator deletion. Mirrors `SimulatorDeletion`. */
export interface SimulatorDeletion {
  kind: "runtime" | "device";
  identifier: string;
  name: string;
  platform: string;
  version: string;
  state: string;
  path: string;
  size_bytes: number | null;
  last_used_at: string | null;
  associated_devices: number;
  safety_status: SafetyStatus;
}

/** A simulator plan is separate from `CleanupPlan`. Mirrors `SimulatorPlan`. */
export interface SimulatorPlan {
  deletions: SimulatorDeletion[];
  total_bytes: number;
  total_bytes_unknown: number;
  blockers: string[];
  ack_reasons: string[];
  permanent: boolean;
}

/** One child directory of a user-selected tool data root. Mirrors `ToolDataRecord`. */
export interface ToolDataRecord {
  path: string;
  name: string;
  kind: "cache" | "unknown";
  size_bytes: number | null;
  file_count: number;
  last_updated_at: string | null;
  cache_tag: boolean;
  safety: SafetyAssessment;
}

/** One immediate child of a user-selected VM directory. Mirrors `VirtualMachineRecord`. */
export interface VirtualMachineRecord {
  path: string;
  name: string;
  kind: "bundle" | "disk_image";
  format: string;
  size_bytes: number | null;
  file_count: number;
  last_updated_at: string | null;
}

/** One VM item selected for the system Trash. Mirrors `VirtualMachineDeletion`. */
export interface VirtualMachineDeletion {
  path: string;
  name: string;
  kind: "bundle" | "disk_image";
  format: string;
  size_bytes: number | null;
  file_count: number;
  last_updated_at: string | null;
}

/** A VM cleanup plan. Mirrors `VirtualMachinePlan`. */
export interface VirtualMachinePlan {
  deletions: VirtualMachineDeletion[];
  total_bytes: number;
  total_bytes_unknown: number;
  blockers: string[];
  ack_reasons: string[];
}

/** The virtual-machine inventory. Mirrors `VirtualMachineSnapshot`. */
export interface VirtualMachineSnapshot {
  schema_version: number;
  surface: "virtual-machines";
  root: string;
  scanned_at: string;
  records: VirtualMachineRecord[];
  warnings: string[];
}

/** One tagged tool-data cache selected for the system Trash. Mirrors `ToolDataDeletion`. */
export interface ToolDataDeletion {
  path: string;
  name: string;
  size_bytes: number | null;
  file_count: number;
  last_updated_at: string | null;
  cache_tag: boolean;
  safety_status: SafetyStatus;
}

/** A tool-data cleanup plan. Mirrors `ToolDataPlan`. */
export interface ToolDataPlan {
  deletions: ToolDataDeletion[];
  total_bytes: number;
  total_bytes_unknown: number;
  blockers: string[];
  ack_reasons: string[];
}

/** One individual Docker container. Mirrors `ContainerRecord`. */
export interface ContainerRecord {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  created_at: string;
  safety: SafetyAssessment;
}

/** One stopped container selected for native removal. Mirrors `ContainerDeletion`. */
export interface ContainerDeletion {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  created_at: string;
  safety_status: SafetyStatus;
}

/** A Docker container cleanup plan. Mirrors `ContainerPlan`. */
export interface ContainerPlan {
  deletions: ContainerDeletion[];
  blockers: string[];
  ack_reasons: string[];
  permanent: boolean;
}

/** One row from Docker's aggregate size report. Mirrors `ContainerRow`. */
export interface ContainerRow {
  kind: string;
  active: number | null;
  total_count: number;
  size: string;
  reclaimable: string;
}

/** The Docker inventory and container list. Mirrors `ContainerSnapshot`. */
export interface ContainerSnapshot {
  schema_version: number;
  surface: "containers";
  available: boolean;
  scanned_at: string;
  rows: ContainerRow[];
  containers: ContainerRecord[];
  warnings: string[];
}

/** The tool-data inventory and tagged-cache cleanup. Mirrors `ToolDataSnapshot`. */
export interface ToolDataSnapshot {
  schema_version: number;
  surface: "tool-data";
  root: string;
  scanned_at: string;
  records: ToolDataRecord[];
  warnings: string[];
  excluded: number;
}

/**
 * The workspace contract is separate from the project snapshot, so it can grow
 * on its own. The Rust core owns the format.
 */
export const WORKSPACE_SCHEMA_VERSION = 1;
export const CACHE_SCHEMA_VERSION = 1;
export const GENERATED_CACHE_SCHEMA_VERSION = 1;
export const SIMULATOR_SCHEMA_VERSION = 1;
export const TOOL_DATA_SCHEMA_VERSION = 1;
export const CONTAINER_SCHEMA_VERSION = 2;
export const VIRTUAL_MACHINE_SCHEMA_VERSION = 1;

/**
 * Clone-level retirement readiness.
 *
 * This is not a worktree verdict and never enters a `CleanupPlan`. When eligible,
 * the linked worktrees are removed through Git and the whole clone then moves to
 * the system Trash. Mirrors `CloneRetirement` in `crates/worktree-core/src/lib.rs`.
 */
export interface CloneRetirement {
  eligible: boolean;
  main_path: string;
  linked_worktrees: string[];
  reasons: Reason[];
}

export interface ProjectSnapshot {
  schema_version: number;
  root: string;
  scanned_at: string;
  default_branch: string | null;
  worktrees: WorktreeRecord[];
  artifacts: ArtifactRecord[];
  /** Clone-level retirement readiness; it never enters a cleanup plan. */
  clone_retirement: CloneRetirement;
  /** Compliance with the disk-hygiene policy; read-only, and never a deletion verdict. */
  hygiene: HygieneReport;
  warnings: string[];
}

export const SNAPSHOT_SCHEMA_VERSION = 4;

/**
 * One numbered rule of `docs/DISK_HYGIENE.md`.
 *
 * Mirrors `HygieneRule` in `crates/worktree-core/src/hygiene.rs`. The identifiers
 * are the document's own, so a finding can be read against the rule it breaks
 * without a lookup table in between. C1–C3 are not here: they are machine-level,
 * and this audit looks at one repository.
 */
export type HygieneRule =
  | "L1"
  | "L2"
  | "L3"
  | "L4"
  | "L5"
  | "L6"
  | "L7"
  | "T1"
  | "T2"
  | "T3"
  | "T4"
  | "T5"
  | "B1"
  | "B1.1"
  | "B2"
  | "B3"
  | "B4"
  | "B5"
  | "Q1"
  | "Q2"
  | "Q3"
  | "X1";

/**
 * How much one finding matters.
 *
 * `unknown` is not a level on the same scale: it says the rule could not be
 * observed, which must never be rendered as either met or broken (D3).
 */
export type HygieneLevel = "ok" | "advisory" | "violation" | "unknown";

/**
 * One policy finding.
 *
 * Mirrors `HygieneFinding` in `crates/worktree-core/src/hygiene.rs`. `args.state`
 * selects the sentence in the message table and the rest of `args` fills it in;
 * `evidence` is the measurement and is shown as it stands.
 */
export interface HygieneFinding {
  rule: HygieneRule;
  level: HygieneLevel;
  /** What it is about: a worktree path, a cache slot, a file, or the repository. */
  subject: string;
  /** The measurement behind the finding. Never empty. */
  evidence: string;
  args: Record<string, DetailArg>;
  /** Set when `.worktree-keep` covers this finding; it is then accepted until that date. */
  waived_until?: string;
}

/** What one rule came to across all its findings. Mirrors `HygieneRuleStatus`. */
export interface HygieneRuleStatus {
  rule: HygieneRule;
  level: HygieneLevel;
  findings: number;
}

/** The audit for one repository. Mirrors `HygieneReport`. */
export interface HygieneReport {
  /** One entry per rule, in policy order — the checklist, decided in Rust. */
  rules: HygieneRuleStatus[];
  /** Violations first, then advisories, then the rules that could not be checked. */
  findings: HygieneFinding[];
  /** Notes about the audit itself, not findings: nothing is known to be wrong. */
  warnings: string[];
}

export interface WorktreeRemovalItem {
  kind: "worktree";
  path: string;
  branch: string | null;
  command: string;
  force: boolean;
  untracked_files: string[];
  /** `null` = unmeasurable, so the plan does not claim a size it cannot know. */
  size_bytes: number | null;
}

export interface TrashMoveItem {
  kind: "artifact";
  path: string;
  artifact_kind: string;
  size_bytes: number | null;
  file_count: number;
  bundled_with_worktree: string | null;
}

export interface CleanupPlan {
  worktree_removals: WorktreeRemovalItem[];
  trash_moves: TrashMoveItem[];
  excluded_unsafe: number;
  total_bytes: number;
  /**
   * How many of the independently deleted items have an unknown size. While this
   * is above zero, `total_bytes` is a lower bound and the 10 GB confirmation
   * threshold cannot be evaluated — the UI must say so instead of implying the
   * total is exact.
   */
  total_bytes_unknown: number;
  blockers: string[];
  ack_reasons: string[];
}

/**
 * What one executed action did, as a stable code rather than a sentence.
 *
 * Mirrors `DetailCode` in `crates/worktree-core/src/lib.rs`. A free English
 * sentence used to travel in the record and be printed as it stood, which is why
 * the detail column stayed English after a language switch and why a re-check
 * failure once put `size=Some(1320274909) files=80703` on the screen. Only the
 * code and raw arguments cross; the wording is in `src/i18n/`.
 */
export type DetailCode =
  | "worktree.not_in_scan"
  | "worktree.changed"
  | "worktree.no_longer_safe"
  | "worktree.removed"
  | "worktree.remnants"
  | "worktree.remove_failed"
  | "worktree.pruned"
  | "worktree.prune_failed"
  | "prunable.metadata_only"
  | "artifact.not_in_scan"
  | "artifact.not_a_known_kind"
  | "artifact.changed"
  | "artifact.no_longer_safe"
  | "artifact.vanished"
  | "artifact.unmeasurable"
  | "artifact.trashed"
  | "artifact.trash_failed"
  | "precondition.failed"
  | "bundled.with_worktree"
  | "clone.not_ready"
  | "clone.retired"
  | "clone.retire_failed"
  | "simulator.not_ready"
  | "simulator.vanished"
  | "simulator.deleted"
  | "simulator.delete_failed"
  | "simulator.still_present"
  | "docker.not_in_scan"
  | "docker.no_longer_stopped"
  | "docker.removed"
  | "docker.remove_failed"
  | "docker.still_present"
  | "tool_data.not_in_scan"
  | "tool_data.changed"
  | "tool_data.no_longer_safe"
  | "tool_data.trashed"
  | "tool_data.trash_failed"
  | "virtual_machine.not_in_scan"
  | "virtual_machine.changed"
  | "virtual_machine.trashed"
  | "virtual_machine.trash_failed";

/** One argument to a `DetailCode`.
 *
 * Raw values only: a byte count arrives as a number and is formatted by
 * `detailArg` in `src/format.ts`, so the unit follows the language the reader is
 * using. `null` is the absence of a measurement and must never render as zero.
 */
export type DetailArg = string | number | boolean | null;

/**
 * What the user did, as distinct from what was deleted.
 *
 * Mirrors `ActivityEvent` in `crates/worktree-core/src/lib.rs`. It is a separate
 * record with a separate reader — the deletion trail in `operations.log` answers
 * "what did this tool remove", this one answers "what did I do".
 */
export interface ActivityEvent {
  at: string;
  action: ActivityAction;
  /** What it happened to: a project path, a setting name, or empty. */
  target: string;
  args: Record<string, DetailArg>;
}

/**
 * The user actions worth being able to look up afterwards.
 *
 * Hovering and focusing are not here, and neither is every checkbox: a log of
 * every toggle answers nothing, and the selection as it stood when the plan was
 * made is already in `plan.generated`.
 */
export type ActivityAction =
  | "scan.started"
  | "scan.finished"
  | "scan.failed"
  | "scan.cancelled"
  | "workspace.discovered"
  | "project.switched"
  | "plan.generated"
  | "plan.exported"
  | "settings.changed"
  | "cleanup.confirmed"
  | "trash.opened";

export interface HistoryEntry {
  at: string;
  action:
    | "worktree-remove"
    | "trash-move"
    | "prune"
    | "clone-retire"
    | "simulator-delete"
    | "docker-remove";
  target: string;
  /** The verdict this deletion was based on; `null` when the record has none. */
  reason_code: ReasonCode | null;
  /** A record written before the codes existed; shown as it stands. */
  reason: string | null;
  result: "ok" | "skipped" | "failed";
  /** `null` = the size was never measurable; must not collapse to 0. */
  size_bytes: number | null;
  detail_code: DetailCode | null;
  detail_args: Record<string, DetailArg>;
  /** A record written before the codes existed; shown as it stands. */
  detail: string | null;
}

export interface ResultEntry {
  action:
    | "worktree-remove"
    | "trash-move"
    | "prune"
    | "clone-retire"
    | "simulator-delete"
    | "docker-remove";
  target: string;
  result: "ok" | "skipped" | "failed";
  detail_code: DetailCode | null;
  detail_args: Record<string, DetailArg>;
  detail: string | null;
  /** `null` = the size was never measurable; must not collapse to 0. */
  size_bytes: number | null;
}

/**
 * The scan knobs the core expects.
 *
 * Durations are milliseconds on the wire so the front end never has to know how
 * Rust encodes a `Duration`. Mirrors `ScanOptions` in
 * crates/worktree-core/src/lib.rs field for field.
 */
export interface ScanOptions {
  max_depth: number;
  per_dir_timeout_ms: number;
  scan_budget_ms: number;
  recent_activity_days: number;
  untracked_as_unsafe: boolean;
  whitelist: string[];
  git_timeout_ms: number;
}

/**
 * The scan failure the Tauri command returns, as a code plus its own facts.
 *
 * The code is the stable part the UI switches on; `detail` is diagnostic text
 * for the operation log and is never rendered as the primary message.
 */
export type ScanFailure =
  | { code: "empty" }
  | { code: "not_found"; path: string }
  | { code: "not_a_git_repository"; path: string; detail: string }
  | { code: "no_repositories"; path: string }
  | { code: "git_unavailable"; detail: string }
  | { code: "task_failed"; detail: string }
  | { code: "unknown"; detail: string };

/**
 * What one execution run produced.
 *
 * Mirrors `ExecutionOutcome` in crates/worktree-core/src/cleanup.rs. `log_error`
 * being set does not mean the run failed: the actions happened, and only the
 * audit trail has a hole in it.
 */
export interface ExecutionOutcome {
  entries: ResultEntry[];
  history: HistoryEntry[];
  log_error: string | null;
}

export interface Settings {
  active_days: number;
  min_artifact_mb: number;
  untracked_is_unsafe: boolean;
  max_depth: number;
  per_dir_timeout_sec: number;
  scan_budget_sec: number;
  extra_scan_paths: string[];
  whitelist_paths: string[];
  protected_branches: string[];
  recent_projects: string[];
  theme: "system" | "light" | "dark";
  /** One language, or follow the system. Persisted with the rest of the settings. */
  locale: LocaleChoice;
  require_project_name: boolean;
}

/**
 * The full label for a status.
 *
 * A function rather than a `Record`, because the message table is rebound when
 * the language changes: a map built at import time would keep handing out the
 * language that was active when the module was first evaluated.
 */
export function statusLabel(status: SafetyStatus): string {
  return messages.status.label[status];
}

/** The one-word form of a status, used where the full label would not fit. */
export function statusShort(status: SafetyStatus): string {
  return messages.status.short[status];
}

export const SEVERITY_RANK: Record<SafetyStatus, number> = {
  Safe: 0,
  Review: 1,
  Unsafe: 2
};

/**
 * Derive a safety assessment from a set of reasons: the level is the most severe
 * one (D2), and an empty list is `Review`, never `Safe` (D3 — silence without
 * evidence cannot be called safe).
 *
 * This helper exists **only** to build the mock snapshot in `src/mock/snapshot.ts`.
 * Production code must consume the `status` produced by the scanner
 * (`crates/worktree-core/src/reason.rs`, `from_reasons`) instead of recomputing it
 * here: two implementations of the same rule will drift.
 */
export function assess(reasons: Reason[]): SafetyAssessment {
  const status = reasons.reduce<SafetyStatus>(
    (worst, reason) => (SEVERITY_RANK[reason.severity] > SEVERITY_RANK[worst] ? reason.severity : worst),
    reasons.length === 0 ? "Review" : "Safe"
  );
  return { status, reasons };
}
