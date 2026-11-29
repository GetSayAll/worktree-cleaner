import type {
  ActivityEvent,
  ArtifactRecord,
  DetailArg,
  HistoryEntry,
  HygieneFinding,
  HygieneLevel,
  HygieneReport,
  HygieneRule,
  HygieneRuleStatus,
  CacheSnapshot,
  ContainerSnapshot,
  GeneratedCacheSnapshot,
  SimulatorSnapshot,
  ToolDataSnapshot,
  VirtualMachineSnapshot,
  ProjectSnapshot,
  WorkspaceSnapshot,
  Reason,
  WorktreeRecord
} from "../types";
import {
  assess,
  CACHE_SCHEMA_VERSION,
  CONTAINER_SCHEMA_VERSION,
  GENERATED_CACHE_SCHEMA_VERSION,
  SIMULATOR_SCHEMA_VERSION,
  TOOL_DATA_SCHEMA_VERSION,
  VIRTUAL_MACHINE_SCHEMA_VERSION,
  SNAPSHOT_SCHEMA_VERSION
} from "../types";

const DAY = 86400_000;

function daysAgo(days: number): string {
  return new Date(Date.now() - days * DAY).toISOString();
}

export const mockRoot = "/Users/andy/MySrc/remote-mic-app";

// Scan output, i.e. data rather than UI chrome: the scanner produces the warning
// text and it travels with the record (development contract D23 / section 3).
// Only the "Scan incomplete · " label in front of it lives in src/i18n/en.ts.
const mockScanWarning =
  "Scanning the .nuxt directory under worktree cursor/perf-audio timed out; the size is recorded as unknown and treated as Needs review";

// The same walk timing out on a *different* directory must not downgrade the
// safety verdict: coverage is git-ignored and regenerable, so it stays Safe while
// only its size stays unknown. "Unmeasurable" and "unsafe" are independent axes.
const mockCoverageWarning =
  "The size of coverage under the main worktree timed out; only the size is unknown, the rebuildable judgement stands and the item stays Safe to delete";

// ---- sample policy audit ----------------------------------------------------
//
// The browser preview has no repository to audit, so this is the report a real
// scan of this layout would produce: four worktrees beside the repository rather
// than under `.worktree/`, one of them past the 30-day ceiling, build output next
// to the manifests, and a volume two points above the freeze line. The roll-up is
// computed from the findings here because sample data has to stay self-consistent;
// the real roll-up happens in `crates/worktree-core/src/hygiene.rs` and the front
// end never derives a level of its own.

const HYGIENE_ORDER: HygieneRule[] = [
  "L1",
  "L2",
  "L3",
  "L4",
  "L5",
  "L6",
  "L7",
  "T1",
  "T2",
  "T3",
  "T4",
  "T5",
  "B1",
  "B1.1",
  "B2",
  "B3",
  "B4",
  "B5",
  "Q1",
  "Q2",
  "Q3",
  "X1"
];

function hygieneFinding(
  rule: HygieneRule,
  level: HygieneLevel,
  subject: string,
  evidence: string,
  args: Record<string, DetailArg>,
  waivedUntil?: string
): HygieneFinding {
  return {
    rule,
    level,
    subject,
    evidence,
    args,
    ...(waivedUntil === undefined ? {} : { waived_until: waivedUntil })
  };
}

function hygieneRules(findings: HygieneFinding[]): HygieneRuleStatus[] {
  const rank: Record<HygieneLevel, number> = { ok: 0, unknown: 1, advisory: 2, violation: 3 };
  return HYGIENE_ORDER.map((rule) => {
    const mine = findings.filter((finding) => finding.rule === rule);
    const level = mine.reduce<HygieneLevel>(
      (worst, finding) => (rank[finding.level] > rank[worst] ? finding.level : worst),
      "ok"
    );
    return { rule, level, findings: mine.length };
  });
}

function notChecked(rule: HygieneRule, evidence: string): HygieneFinding {
  return hygieneFinding(rule, "unknown", mockRoot, evidence, { state: "not_checkable" });
}

const mockHygieneFindings: HygieneFinding[] = [
  hygieneFinding("L1", "violation", `${mockRoot}--cursor-perf`, `declared root: ${mockRoot}/.worktree`, {
    state: "outside_repository",
    expected: `${mockRoot}/.worktree`
  }),
  hygieneFinding("L1", "violation", `${mockRoot}--codex-fix-ble`, `declared root: ${mockRoot}/.worktree`, {
    state: "outside_repository",
    expected: `${mockRoot}/.worktree`
  }),
  hygieneFinding("L1", "violation", `${mockRoot}--claude-ui`, `declared root: ${mockRoot}/.worktree`, {
    state: "outside_repository",
    expected: `${mockRoot}/.worktree`
  }),
  hygieneFinding("T4", "violation", `${mockRoot}--cursor-perf`, `directory created at ${daysAgo(41)}`, {
    state: "past_ceiling",
    days: 41,
    ceiling: 30
  }),
  hygieneFinding("B1", "violation", `${mockRoot}/node_modules`, `not under ${mockRoot}/build-cache/: node_modules`, {
    state: "outside_declared",
    kind: "node_modules"
  }),
  // The one rule whose id carries a dot. It is in the sample on purpose: the
  // message table cannot hold a dotted key, so this is the id most likely to
  // render as a bare `B1.1` with no sentence beside it.
  hygieneFinding("B1.1", "advisory", `${mockRoot}/target`, "git status --porcelain: ?? target/", {
    state: "untracked_in_status",
    kind: "target"
  }),
  hygieneFinding(
    "L5",
    "violation",
    mockRoot,
    ".git/info/exclude:3: /.worktree/ (for .worktree/__probe__)",
    {
      state: "local_only",
      entry: "/.worktree/",
      pattern: "/.worktree/",
      source: ".git/info/exclude",
      line: 3
    }
  ),
  hygieneFinding("Q1", "advisory", mockRoot, "57 GB of 494 GB available (12%)", {
    state: "warning",
    percent: 12,
    available: 57_000_000_000,
    total: 494_000_000_000
  }),
  hygieneFinding("T2", "advisory", `${mockRoot}--claude-ui`, "merged into the default branch: claude/ui", {
    state: "merged_still_present",
    branch: "claude/ui"
  }),
  hygieneFinding("T3", "advisory", `${mockRoot}--cursor-perf`, `last commit at ${daysAgo(9)}`, {
    state: "stale",
    days: 9,
    dirty: 0,
    untracked: 0
  }),
  hygieneFinding("B2", "advisory", `${mockRoot}/build-cache`, "remote-mic-app--claude-ui, remote-mic-app--cursor-perf", {
    state: "missing_slots",
    count: 2,
    slots: "remote-mic-app--claude-ui, remote-mic-app--cursor-perf"
  }),
  hygieneFinding("X1", "advisory", `${mockRoot}/.claude/worktrees/payout-legal-name`, ".worktree-keep:4: expired 2026-09-30", {
    state: "dangling",
    line: 4
  }),
  // One accepted exception, so the page shows what a waiver looks like: the path
  // stays, the reason is on record, and the date it stops applying is visible.
  hygieneFinding(
    "B1",
    "ok",
    `${mockRoot}/coverage`,
    `not under ${mockRoot}/build-cache/: coverage`,
    { state: "outside_declared", kind: "coverage" },
    "2026-12-31"
  ),
  notChecked("L2", "a second clone of this repository, if one exists, is not inside the scanned path"),
  notChecked("L6", "git clean is not logged, so no scan can see a command that has already run"),
  notChecked("L7", "editor search and platform indexing are configured outside the repository"),
  notChecked("T5", "a session's exit is not recorded anywhere a scan can read"),
  notChecked("B3", "which dependencies a build shares is decided by its own configuration"),
  notChecked("B4", "whether something reads the cache as an input cannot be established by reading it"),
  notChecked("Q3", "admission runs before creation; a scan only sees what already exists")
];

const mockHygiene: HygieneReport = {
  rules: hygieneRules(mockHygieneFindings),
  findings: mockHygieneFindings,
  warnings: []
};

/**
 * Sample cache records for the browser preview. They are intentionally small;
 * the real scanner reads the cache roots on the machine.
 */
/**
 * Sample workspace discovery for the browser preview. Selecting a repository
 * still opens the ordinary sample scan; this page never becomes a batch cleanup.
 */
export const mockWorkspaceSnapshot: WorkspaceSnapshot = {
  schema_version: 1,
  root: "/Users/andy/Develop/Src/AISrc",
  scanned_at: new Date().toISOString(),
  repositories: [
    {
      path: "/Users/andy/Develop/Src/AISrc/sayall-private-platform",
      name: "sayall-private-platform",
      worktree_count: 37
    },
    {
      path: "/Users/andy/Develop/Src/AISrc/open-voice-bridge",
      name: "open-voice-bridge",
      worktree_count: 15
    }
  ],
  warnings: []
};

export const mockCacheSnapshot: CacheSnapshot = {
  schema_version: CACHE_SCHEMA_VERSION,
  scanned_at: new Date().toISOString(),
  records: [
    {
      path: "/Users/andy/Library/Caches/ms-playwright",
      kind: "cache",
      ecosystem: "system",
      project_root: "/Users/andy/Library/Caches",
      worktree_path: null,
      size_bytes: 1_100_000_000,
      file_count: 0,
      last_updated_at: daysAgo(10),
      git_ignored: null,
      git_tracked: null,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.rebuildable",
          severity: "Safe",
          text: "regenerable cache directory",
          evidence: "known cache kind playwright; it can be rebuilt by its owning tool"
        }
      ])
    },
    {
      path: "/Users/andy/Library/Caches/test-build",
      kind: "cache",
      ecosystem: "system",
      project_root: "/Users/andy/Library/Caches",
      worktree_path: null,
      size_bytes: 16_100_000_000,
      file_count: 0,
      last_updated_at: daysAgo(30),
      git_ignored: null,
      git_tracked: null,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.unknown_cache",
          severity: "Review",
          text: "cache owner is not recognised",
          evidence: "test-build is under a known cache root but has no entry in the cache table"
        }
      ])
    }
  ],
  warnings: []
};

/**
 * Sample CACHEDIR.TAG build roots for the browser preview. These are not
 * repositories and not system caches; the paths mirror a design-artifacts batch.
 */
export const mockGeneratedCacheSnapshot: GeneratedCacheSnapshot = {
  schema_version: GENERATED_CACHE_SCHEMA_VERSION,
  root: "/Users/andy/Develop/Src/AISrc/design-artifacts",
  scanned_at: new Date().toISOString(),
  records: [
    {
      path: "/Users/andy/Develop/Src/AISrc/design-artifacts/sayall-permission-rename-20261121/host-build",
      kind: "build-cache",
      ecosystem: "system",
      project_root: "/Users/andy/Develop/Src/AISrc/design-artifacts/sayall-permission-rename-20261121",
      worktree_path: null,
      size_bytes: 917_000_000,
      file_count: 12_400,
      last_updated_at: daysAgo(20),
      git_ignored: null,
      git_tracked: null,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.rebuildable",
          severity: "Safe",
          text: "regenerable cache directory",
          evidence: "known cache host-build (build-cache); it can be rebuilt by its owning tool"
        }
      ])
    },
    {
      path: "/Users/andy/Develop/Src/AISrc/design-artifacts/sayall-permission-rename-20261121/host-build-private",
      kind: "build-cache",
      ecosystem: "system",
      project_root: "/Users/andy/Develop/Src/AISrc/design-artifacts/sayall-permission-rename-20261121",
      worktree_path: null,
      size_bytes: 4_300_000_000,
      file_count: 61_000,
      last_updated_at: daysAgo(20),
      git_ignored: null,
      git_tracked: null,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.rebuildable",
          severity: "Safe",
          text: "regenerable cache directory",
          evidence: "known cache host-build-private (build-cache); it can be rebuilt by its owning tool"
        }
      ])
    }
  ],
  warnings: []
};

export const mockSnapshot: ProjectSnapshot = {
  // Never hand-write this number: the Rust core defines the same constant
  // (crates/worktree-core/src/lib.rs) and src/architecture.test.ts fails when the
  // two drift apart.
  schema_version: SNAPSHOT_SCHEMA_VERSION,
  root: mockRoot,
  scanned_at: new Date().toISOString(),
  default_branch: "main",
  warnings: [mockScanWarning, mockCoverageWarning],
  worktrees: [
    {
      path: mockRoot,
      branch: "main",
      head: "7c41d9a",
      is_main: true,
      is_detached: false,
      is_locked: false,
      is_prunable: false,
      dirty_files: 0,
      untracked_files: 0,
      untracked_file_list: [],
      ahead: 0,
      behind: 0,
      has_upstream: true,
      merged_into_default: true,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(0),
      agent: null,
      size_bytes: 486_000_000,
      safety: assess([
        { code: "wt.main", severity: "Unsafe", text: "This is the main worktree", evidence: "first entry in git worktree list" },
        { code: "wt.clean", severity: "Safe", text: "clean working tree", evidence: "no uncommitted changes" }
      ])
    },
    {
      path: `${mockRoot}--codex-fix-ble`,
      branch: "codex/fix-ble-reconnect",
      head: "b83e210",
      is_main: false,
      is_detached: false,
      is_locked: false,
      is_prunable: false,
      dirty_files: 0,
      untracked_files: 0,
      untracked_file_list: [],
      ahead: 0,
      behind: 0,
      has_upstream: true,
      merged_into_default: true,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(26),
      agent: "codex",
      size_bytes: 1_900_000_000,
      safety: assess([
        { code: "wt.clean", severity: "Safe", text: "clean working tree", evidence: "no uncommitted changes, no untracked files" },
        { code: "wt.merged", severity: "Safe", text: "merged into main", evidence: "merge-base determines it is an ancestor" }
      ])
    },
    {
      path: `${mockRoot}--claude-ui`,
      branch: "claude/ui-refresh",
      head: "41ab7c3",
      is_main: false,
      is_detached: false,
      is_locked: false,
      is_prunable: false,
      dirty_files: 3,
      untracked_files: 2,
      untracked_file_list: ["src/components/AudioMeter.vue.bak", "notes/scratch.md"],
      ahead: 2,
      behind: 0,
      has_upstream: true,
      merged_into_default: false,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(1),
      agent: "claude",
      size_bytes: 1_100_000_000,
      safety: assess([
        { code: "wt.dirty", severity: "Unsafe", text: "uncommitted changes", evidence: "3 files have uncommitted changes" },
        { code: "wt.unpushed_branch", severity: "Review", text: "commits not pushed to the upstream branch", evidence: "2 commits not pushed to origin/feature; the branch ref is kept when the worktree is removed" },
        { code: "wt.unmerged", severity: "Review", text: "not merged into main", evidence: "merge-base determines it is not an ancestor" }
      ])
    },
    {
      path: `${mockRoot}--cursor-perf`,
      branch: "cursor/perf-audio",
      head: "9de04f1",
      is_main: false,
      is_detached: false,
      is_locked: false,
      is_prunable: false,
      dirty_files: 0,
      untracked_files: 0,
      untracked_file_list: [],
      ahead: 0,
      behind: 0,
      has_upstream: false,
      merged_into_default: false,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(2),
      agent: "cursor",
      size_bytes: 2_400_000_000,
      safety: assess([
        { code: "wt.unmerged", severity: "Review", text: "not merged into main", evidence: "merge-base determines it is not an ancestor" },
        { code: "wt.recent_activity", severity: "Review", text: "changed within the last 7 days", evidence: "last activity: 2 days ago" }
      ])
    },
    {
      path: `${mockRoot}--review-locked`,
      branch: "review/audio-regression",
      head: "2f8b5c0",
      is_main: false,
      is_detached: false,
      is_locked: true,
      is_prunable: false,
      dirty_files: 0,
      untracked_files: 4,
      untracked_file_list: [
        "fixtures/loop-48k.wav",
        "fixtures/loop-44k.wav",
        "fixtures/noise.wav",
        "scripts/repro.sh"
      ],
      ahead: 0,
      behind: 1,
      has_upstream: true,
      merged_into_default: false,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(11),
      agent: null,
      size_bytes: 640_000_000,
      safety: assess([
        { code: "wt.locked", severity: "Unsafe", text: "locked by Git", evidence: "porcelain marks it as locked" },
        { code: "wt.untracked", severity: "Review", text: "untracked files", evidence: "4 untracked files" }
      ])
    },
    {
      path: `${mockRoot}--wt-gone`,
      branch: "spike/old-encoder",
      head: "1a7f002",
      is_main: false,
      is_detached: false,
      is_locked: false,
      is_prunable: true,
      dirty_files: 0,
      untracked_files: 0,
      untracked_file_list: [],
      ahead: 0,
      behind: 0,
      has_upstream: true,
      merged_into_default: true,
      absorbed_into_default: false,
      stash_count: 1,
      last_updated_at: daysAgo(58),
      agent: null,
      size_bytes: 0,
      safety: assess([
        {
          code: "wt.prunable",
          severity: "Safe",
          text: "working directory no longer exists",
          evidence: "only cleans .git/worktrees metadata"
        }
      ])
    }
  ] as WorktreeRecord[],
  artifacts: [
    {
      path: `${mockRoot}/node_modules`,
      kind: "node_modules",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: 412_000_000,
      file_count: 18240,
      last_updated_at: daysAgo(3),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm install", evidence: "package-lock.json exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:12" },
        { code: "af.recent_activity", severity: "Review", text: "changed within the last 7 days", evidence: "last activity: 3 days ago" }
      ])
    },
    {
      path: `${mockRoot}/.venv`,
      kind: ".venv",
      ecosystem: "python",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: 214_000_000,
      file_count: 9860,
      last_updated_at: daysAgo(44),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with uv sync", evidence: "pyproject.toml exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:24" }
      ])
    },
    {
      path: `${mockRoot}/dist`,
      kind: "dist",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: 48_000_000,
      file_count: 210,
      last_updated_at: daysAgo(31),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm run build", evidence: "scripts.build exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:6" }
      ])
    },
    {
      path: `${mockRoot}/.turbo`,
      kind: ".turbo",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: 96_000_000,
      file_count: 1204,
      last_updated_at: daysAgo(61),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "build cache, can be regenerated", evidence: "turbo.json exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:9" }
      ])
    },
    {
      path: `${mockRoot}/crates/remote-mic-core/build`,
      kind: "build",
      ecosystem: "rust",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: 6_200_000,
      file_count: 23,
      last_updated_at: daysAgo(70),
      git_ignored: false,
      git_tracked: true,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.git_tracked",
          severity: "Unsafe",
          text: "the directory contains files committed to the repository",
          evidence: "git ls-files matches 23 files, so it is not a pure build artifact"
        }
      ])
    },
    {
      path: `${mockRoot}/apps/desktop/node_modules`,
      kind: "node_modules",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: null,
      file_count: 0,
      last_updated_at: daysAgo(12),
      git_ignored: true,
      git_tracked: false,
      is_symlink: true,
      symlink_target: "/Users/andy/toolchains/pnpm-store/node_modules",
      safety: assess([
        {
          code: "af.symlink_outside",
          severity: "Unsafe",
          text: "symlink pointing outside the project",
          evidence: "target /Users/andy/toolchains/pnpm-store/node_modules is outside the project root; deleting it would damage a shared directory"
        }
      ])
    },
    {
      path: `${mockRoot}--codex-fix-ble/target`,
      kind: "target",
      ecosystem: "rust",
      project_root: `${mockRoot}--codex-fix-ble`,
      worktree_path: `${mockRoot}--codex-fix-ble`,
      size_bytes: 3_100_000_000,
      file_count: 24880,
      last_updated_at: daysAgo(22),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with cargo build", evidence: "Cargo.toml exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:1" }
      ])
    },
    {
      path: `${mockRoot}--codex-fix-ble/dist`,
      kind: "dist",
      ecosystem: "node",
      project_root: `${mockRoot}--codex-fix-ble`,
      worktree_path: `${mockRoot}--codex-fix-ble`,
      size_bytes: 62_000_000,
      file_count: 264,
      last_updated_at: daysAgo(25),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm run build", evidence: "scripts.build exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:6" }
      ])
    },
    {
      path: `${mockRoot}--claude-ui/node_modules`,
      kind: "node_modules",
      ecosystem: "node",
      project_root: `${mockRoot}--claude-ui`,
      worktree_path: `${mockRoot}--claude-ui`,
      size_bytes: 388_000_000,
      file_count: 17910,
      last_updated_at: daysAgo(1),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm install", evidence: "package-lock.json exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:12" },
        { code: "af.recent_activity", severity: "Review", text: "changed within the last 7 days", evidence: "last activity: 1 day ago" }
      ])
    },
    {
      path: `${mockRoot}--claude-ui/.next`,
      kind: ".next",
      ecosystem: "node",
      project_root: `${mockRoot}--claude-ui`,
      worktree_path: `${mockRoot}--claude-ui`,
      size_bytes: 178_000_000,
      file_count: 3410,
      last_updated_at: daysAgo(1),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with next build", evidence: "next.config.ts exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:8" },
        { code: "af.recent_activity", severity: "Review", text: "changed within the last 7 days", evidence: "last activity: 1 day ago" }
      ])
    },
    {
      // The longest path shape a real scan produces: an agent's nested worktree
      // directory, whose relative path is long enough to have been the one value
      // on the list pages that could not be shortened. The layout checks read it,
      // so a row that wraps its name again fails `pnpm test:layout` rather than
      // waiting to be seen on a screen.
      path: `${mockRoot}/.claude/worktrees/payout-legal-name/node_modules`,
      kind: "node_modules",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: null,
      size_bytes: 1_350_000_000,
      file_count: 83_401,
      last_updated_at: daysAgo(34),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm install", evidence: "package-lock.json exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:72" }
      ])
    },
    {
      path: `${mockRoot}--cursor-perf/target`,
      kind: "target",
      ecosystem: "rust",
      project_root: `${mockRoot}--cursor-perf`,
      worktree_path: `${mockRoot}--cursor-perf`,
      size_bytes: 2_200_000_000,
      file_count: 21340,
      last_updated_at: daysAgo(2),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with cargo build", evidence: "Cargo.toml exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:1" },
        { code: "af.recent_activity", severity: "Review", text: "changed within the last 7 days", evidence: "last activity: 2 days ago" }
      ])
    },
    {
      path: `${mockRoot}--cursor-perf/node_modules`,
      kind: "node_modules",
      ecosystem: "node",
      project_root: `${mockRoot}--cursor-perf`,
      worktree_path: `${mockRoot}--cursor-perf`,
      size_bytes: 401_000_000,
      file_count: 18020,
      last_updated_at: daysAgo(9),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "rebuildable with npm install", evidence: "package-lock.json exists" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:12" }
      ])
    },
    {
      path: `${mockRoot}--cursor-perf/coverage`,
      kind: "coverage",
      ecosystem: "node",
      project_root: `${mockRoot}--cursor-perf`,
      worktree_path: `${mockRoot}--cursor-perf`,
      size_bytes: 12_000_000,
      file_count: 84,
      last_updated_at: daysAgo(45),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "can be regenerated by running tests", evidence: "vitest --coverage" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:15" }
      ])
    },
    {
      path: `${mockRoot}--cursor-perf/.nuxt`,
      kind: ".nuxt",
      ecosystem: "node",
      project_root: `${mockRoot}--cursor-perf`,
      worktree_path: `${mockRoot}--cursor-perf`,
      size_bytes: null,
      file_count: 0,
      last_updated_at: null,
      git_ignored: true,
      git_tracked: null,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        {
          code: "af.cannot_verify",
          severity: "Review",
          text: "could not complete the check",
          evidence: "size scan timed out (30s); cannot confirm whether it contains committed files"
        }
      ])
    },
    {
      // Safe to delete, but the size walk timed out: `size_bytes` stays null so
      // the UI shows "unknown" and every total that includes it is a lower bound.
      path: `${mockRoot}/coverage`,
      kind: "coverage",
      ecosystem: "node",
      project_root: mockRoot,
      worktree_path: mockRoot,
      size_bytes: null,
      file_count: 0,
      last_updated_at: daysAgo(38),
      git_ignored: true,
      git_tracked: false,
      is_symlink: false,
      symlink_target: null,
      safety: assess([
        { code: "af.rebuildable", severity: "Safe", text: "can be regenerated by running tests", evidence: "vitest --coverage" },
        { code: "af.git_ignored", severity: "Safe", text: "ignored by .gitignore", evidence: ".gitignore:15" }
      ])
    }
  ] as ArtifactRecord[],
  clone_retirement: {
    eligible: false,
    main_path: mockRoot,
    linked_worktrees: [`${mockRoot}--codex-fix-ble`, `${mockRoot}--cursor-perf`],
    reasons: [
      {
        code: "cl.not_ready",
        severity: "Review",
        text: "the clone cannot be retired",
        evidence: "the sample main worktree has a stash entry and linked worktrees remain"
      }
    ]
  },
  hygiene: mockHygiene
};

/** Sample user actions for the browser preview, newest last like the real log. */
export const mockActivity: ActivityEvent[] = [
  {
    at: "2026-10-12T09:04:11.000Z",
    action: "scan.started",
    target: mockRoot,
    args: {}
  },
  {
    at: "2026-10-12T09:04:13.000Z",
    action: "scan.finished",
    target: mockRoot,
    args: { worktrees: 5, artifacts: 14, sample: true }
  },
  {
    at: "2026-10-12T09:05:02.000Z",
    action: "settings.changed",
    target: "whitelist_paths",
    args: { before: "", after: "~/Archive" }
  },
  {
    at: "2026-10-12T09:05:40.000Z",
    action: "plan.generated",
    target: mockRoot,
    // The figure the plan page showed, so the preview's history reads like a real
    // one instead of trailing an empty placeholder.
    args: { worktrees: 2, artifacts: 12, total_bytes: 8_214_000_000 }
  },
  {
    at: "2026-10-12T09:06:01.000Z",
    action: "cleanup.confirmed",
    target: mockRoot,
    args: { worktrees: 2, artifacts: 12, forced: 1, typed_name: true }
  }
];

export const mockHistory: HistoryEntry[] = [
  {
    at: daysAgo(4),
    action: "trash-move",
    target: `${mockRoot}--codex-fix-ble/target/debug/incremental`,
    reason_code: "af.rebuildable", reason: null,
    result: "ok",
    size_bytes: 812_000_000,
    detail_code: "artifact.trashed", detail_args: {}, detail: null
  },
  {
    at: daysAgo(4),
    action: "worktree-remove",
    target: `${mockRoot}--codex-old-spike`,
    reason_code: "wt.clean", reason: null,
    result: "ok",
    size_bytes: 1_240_000_000,
    detail_code: "worktree.removed", detail_args: {}, detail: null
  },
  {
    at: daysAgo(4),
    action: "trash-move",
    target: `${mockRoot}/apps/desktop/node_modules`,
    reason_code: "af.symlink_outside", reason: null,
    result: "skipped",
    size_bytes: 0,
    detail_code: "precondition.failed", detail_args: {}, detail: null
  },
  {
    at: daysAgo(11),
    action: "trash-move",
    target: `${mockRoot}/crates/remote-mic-core/build`,
    reason_code: "af.rebuildable", reason: null,
    result: "failed",
    size_bytes: 6_200_000,
    detail_code: "artifact.no_longer_safe",
      detail_args: { reason: "af.git_tracked" },
      detail: null
  }
];

/**
 * Sample simulator inventory for the browser preview. The first runtime is
 * rebuildable; the second has a booted device and is Unsafe; the device itself
 * is Review because its data can hold local state.
 */
export const mockSimulatorSnapshot: SimulatorSnapshot = {
  schema_version: SIMULATOR_SCHEMA_VERSION,
  surface: "simulators",
  supported: true,
  scanned_at: new Date().toISOString(),
  records: [
    {
      kind: "runtime",
      identifier: "com.apple.CoreSimulator.SimRuntime.iOS-18-4",
      name: "iOS 18.4",
      platform: "iOS",
      version: "18.4",
      state: "available",
      path: "/Library/Developer/CoreSimulator/Volumes/iOS_22E238/Library/Developer/CoreSimulator/Profiles/Runtimes/iOS 18.4.simruntime",
      size_bytes: 4_800_000_000,
      last_used_at: daysAgo(45),
      associated_devices: 0,
      is_booted: false,
      is_available: true,
      safety: assess([
        {
          code: "sim.rebuildable",
          severity: "Safe",
          text: "regenerable simulator runtime",
          evidence: "no device references it; Apple can download the runtime again"
        }
      ])
    },
    {
      kind: "runtime",
      identifier: "com.apple.CoreSimulator.SimRuntime.iOS-27-0",
      name: "iOS 27.0",
      platform: "iOS",
      version: "27.0",
      state: "available",
      path: "/Library/Developer/CoreSimulator/Volumes/iOS_24A434/Library/Developer/CoreSimulator/Profiles/Runtimes/iOS 27.0.simruntime",
      size_bytes: 6_200_000_000,
      last_used_at: daysAgo(1),
      associated_devices: 1,
      is_booted: true,
      is_available: true,
      safety: assess([
        {
          code: "sim.in_use",
          severity: "Unsafe",
          text: "a device using this runtime is booted",
          evidence: "1 booted device references this runtime"
        }
      ])
    },
    {
      kind: "device",
      identifier: "6B62319C-2099-4A10-A1FF-51E7A70884B3",
      name: "iPhone 18 Pro",
      platform: "iOS",
      version: "iOS 27.0",
      state: "booted",
      path: "/Users/andy/Library/Developer/CoreSimulator/Devices/6B62319C-2099-4A10-A1FF-51E7A70884B3/data",
      size_bytes: 5_400_000_000,
      last_used_at: daysAgo(0),
      associated_devices: 0,
      is_booted: true,
      is_available: true,
      safety: assess([
        {
          code: "sim.in_use",
          severity: "Unsafe",
          text: "the simulator device is booted",
          evidence: "xcrun reports state=Booted"
        },
        {
          code: "sim.device_data",
          severity: "Review",
          text: "the device may hold local app state",
          evidence: "simctl data can contain app data that is not in a repository"
        }
      ])
    }
  ],
  warnings: []
};

/** Sample read-only tool-data inventory for the browser preview. */
export const mockToolDataSnapshot: ToolDataSnapshot = {
  schema_version: TOOL_DATA_SCHEMA_VERSION,
  surface: "tool-data",
  root: "/Users/andy/.codex",
  scanned_at: new Date().toISOString(),
  records: [
    {
      path: "/Users/andy/.codex/cache",
      name: "cache",
      kind: "cache",
      size_bytes: 1_300_000_000,
      file_count: 4200,
      last_updated_at: daysAgo(40),
      cache_tag: true,
      safety: assess([
        {
          code: "af.rebuildable",
          severity: "Safe",
          text: "tagged cache directory",
          evidence: "CACHEDIR.TAG carries the standard signature; the owning tool declared this tree disposable"
        }
      ])
    },
    {
      path: "/Users/andy/.codex/state",
      name: "state",
      kind: "unknown",
      size_bytes: 840_000_000,
      file_count: 180,
      last_updated_at: daysAgo(2),
      cache_tag: false,
      safety: assess([
        {
          code: "af.unknown_cache",
          severity: "Review",
          text: "not a proven cache",
          evidence: "CACHEDIR.TAG is absent; this remains a read-only inventory row"
        }
      ])
    }
  ],
  warnings: [],
  excluded: 2
};

/** Sample read-only virtual-machine inventory for the browser preview. */
export const mockVirtualMachineSnapshot: VirtualMachineSnapshot = {
  schema_version: VIRTUAL_MACHINE_SCHEMA_VERSION,
  surface: "virtual-machines",
  root: "/Users/andy/VMs",
  scanned_at: new Date().toISOString(),
  records: [
    {
      path: "/Users/andy/VMs/Windows 11.pvm",
      name: "Windows 11.pvm",
      kind: "bundle",
      format: "pvm",
      size_bytes: 42_000_000_000,
      file_count: 180,
      last_updated_at: daysAgo(34)
    },
    {
      path: "/Users/andy/VMs/Ubuntu 24.04.utm",
      name: "Ubuntu 24.04.utm",
      kind: "bundle",
      format: "utm",
      size_bytes: 18_400_000_000,
      file_count: 42,
      last_updated_at: daysAgo(12)
    },
    {
      path: "/Users/andy/VMs/debian-12.qcow2",
      name: "debian-12.qcow2",
      kind: "disk_image",
      format: "qcow2",
      size_bytes: 8_200_000_000,
      file_count: 1,
      last_updated_at: daysAgo(64)
    },
    {
      path: "/Users/andy/VMs/fedora.iso",
      name: "fedora.iso",
      kind: "disk_image",
      format: "iso",
      size_bytes: 2_100_000_000,
      file_count: 1,
      last_updated_at: daysAgo(120)
    }
  ],
  warnings: []
};

/** Sample Docker size report for the browser preview; read-only. */
export const mockContainerSnapshot: ContainerSnapshot = {
  schema_version: CONTAINER_SCHEMA_VERSION,
  surface: "containers",
  available: true,
  scanned_at: new Date().toISOString(),
  rows: [
    { kind: "Images", active: 7, total_count: 27, size: "10.05GB", reclaimable: "8.34GB (82%)" },
    { kind: "Containers", active: 0, total_count: 10, size: "4.397MB", reclaimable: "4.397MB (100%)" },
    { kind: "Local Volumes", active: 4, total_count: 7, size: "868MB", reclaimable: "152.9MB (17%)" },
    { kind: "Build Cache", active: 0, total_count: 476, size: "1.984GB", reclaimable: "1.984GB" }
  ],
  containers: [
    {
      id: "6f2f1d1a6a0e",
      name: "local-api",
      image: "worktree-cleaner-api:dev",
      state: "exited",
      status: "Exited (0) 2 days ago",
      created_at: "2026-11-20 10:00:00 +0800 CST",
      safety: assess([
        {
          code: "dk.stopped",
          severity: "Review",
          text: "the stopped container may hold local data",
          evidence: "Docker reports state=exited; its writable layer is not an image"
        }
      ])
    },
    {
      id: "b7e7f6d4c2a1",
      name: "local-db",
      image: "postgres:17",
      state: "running",
      status: "Up 4 hours",
      created_at: "2026-11-29 09:00:00 +0800 CST",
      safety: assess([
        {
          code: "dk.running",
          severity: "Unsafe",
          text: "the container is in use",
          evidence: "Docker reports state=running"
        }
      ])
    }
  ],
  warnings: []
};

export const scanTrace = [
  // The real scanner parses the NUL-separated form: a line-based parse would
  // truncate a path containing a newline and report a live worktree as gone.
  "git worktree list --porcelain -z",
  "status --porcelain=v2 --branch @ remote-mic-app--claude-ui",
  "merge-base --is-ancestor 9de04f1 main @ remote-mic-app--cursor-perf",
  "stash list --format=%gd @ remote-mic-app → 1 entry, repository-wide",
  "scan remote-mic-app--codex-fix-ble/target …",
  "scan remote-mic-app--cursor-perf/target …",
  "check-ignore remote-mic-app/.turbo",
  "ls-files crates/remote-mic-core/build → 23 tracked files",
  "readlink apps/desktop/node_modules → /Users/andy/toolchains/pnpm-store/node_modules",
  "activity re-check: remote-mic-app--cursor-perf/target last activity 2 days ago"
];
