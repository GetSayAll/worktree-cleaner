# Worktree Cleaner Product Plan

A safety audit tool for generated data on a developer machine. It began with Git
worktrees and build artifacts and now applies the same evidence-first model to the
other data that coding agents and development tools leave behind. Read-only
scanning by default; before deletion it gives verifiable reasons. Directories go
through the system Trash; worktrees are permanently removed through Git's worktree
API; a tool-owned resource that cannot use either path gets its own native surface
and its own confirmation.

Platforms: macOS, Windows. Tech: Vue 3 + Tauri 2 + Rust (worktree-core).

---

## 1. Product positioning

**One-liner**: let developers safely reclaim the disk that vibe coding leaves
behind — worktrees, build outputs, caches, simulator images, agent tool data,
containers, and virtual machines — with evidence for every deletion.

**The real problem**

Vibe coding creates generated data faster than a person can review it. The sizes
and locations differ; the loss question does not.

1. Codex / Claude Code / Cursor / WorkBuddy / Aider each create their own worktrees, scattered next to the repository, and nobody remembers which one is still useful. `git worktree list` only shows paths and HEAD; it can't tell you "whether this one can be deleted."
2. Build artifacts (`node_modules`, `target`, `dist`) easily run to several GB, but one wrong deletion means re-downloading or recompiling; some directories have names that look like artifacts but have actually been committed into the repository, so deleting them loses work.
3. Coding agents and development tools also leave caches, simulator runtimes, browser automation data, and tool-owned state outside every repository. Generic cleaners either cannot see them, or delete by directory name; a session history, a credential store, and a regenerable cache can sit under the same tool directory.
4. Existing tools are either pure command line (like `mo purge`) with no GUI, or "one-click cleanup" that takes the judgment away — users can't see the deletion reason and don't dare to use it.

**Core invariants (spanning all features)**

- A deletion decision must rest on a verifiable piece of evidence (command output, path, count), not "looks like garbage."
- If evidence can't be obtained, treat it as "unknown", and unknown is never judged safe to delete.
- Every supported surface is separate: it has its own records and evidence rule, plus its own plan, re-check, executor, and result copy when it has a deletion path. A read-only surface may ship first, but it has no deletion entry point. No surface may enter another surface's plan, and no cross-surface "clean everything" action exists.
- An agent's or a tool's private directory layout is never proof. A surface must establish ownership and regenerability from a standard marker, an official tool cache location, a native tool API, or explicit user configuration.
- Never permanently delete artifact directory contents; artifact directories go to the system Trash. Worktrees are permanently removed through Git's worktree API. A resource that cannot safely move through the Trash may use its tool's native deletion API only when that surface is explicitly defined, and the plan and result must say that the action is permanent.
- Session histories, transcripts, memories, credentials, user documents, and evidence stores are never cache records, even when they live under a tool's directory.
- The main working tree can never be removed as a worktree. A separate whole-clone removal action can move the **whole clone** to the system Trash after the main worktree is clean and every linked worktree is Safe; it never deletes the main tree in place, and never batches two clones.

**Target users**: intermediate and advanced developers who use 2 or more AI coding agents and several local toolchains; their own machines, with sufficient local permissions, and no enterprise centralized control.

**The name**: the product keeps the name Worktree Cleaner. Git worktrees are the original and hardest surface: they hold uncommitted work and Git metadata, and a wrong verdict loses work. The name records where the product started; the scope is the development environment that vibe coding fills with generated data.

**Delivery form**: no pure web version. There are three delivery forms — "read-only report → local daemon + browser → Tauri desktop shell" — defined in Section 10, with phasing in Section 8.

### 1.1 Cleanup surfaces

Each row is a separate safety surface. "Candidate" means the direction is defined
but no deletion entry point ships until its evidence rule, executor, re-check, and
copy are implemented and tested. A read-only surface has its own page and inventory
but no checkbox, plan, or execute command.

| Surface | Status | Ownership and regenerability evidence | Removal and recoverability |
|---|---|---|---|
| Git worktrees and independent clones | shipped | Git metadata, worktree status, upstream and merge facts, path guard, whitelist | Worktrees through Git's worktree API; whole clone through the system Trash; branch refs remain |
| Repository build artifacts | shipped | recognised kind, Git tracked/ignored state, activity, credentials, symlink checks | System Trash; recoverable until emptied |
| Tagged build caches | shipped | `CACHEDIR.TAG`, credentials, activity, symlink and whitelist checks | System Trash; recoverable |
| Known system and tool caches | shipped | known cache-root table (including npm, pnpm, Cargo, SwiftPM, Playwright, Homebrew, uv, pip, Go modules), owner evidence, activity, credentials | System Trash; recoverable |
| Simulator runtimes and devices | shipped | native inventory plus age and in-use facts | native `simctl` API; permanent, explicitly confirmed |
| Agent tool data | cleanup shipped for tagged caches; unknown rows read-only | a valid `CACHEDIR.TAG` signature; unknown or session-shaped children are never candidates | System Trash; recoverable; session and evidence data are never records |
| Container data | stopped-container cleanup shipped; aggregate report read-only | Docker's own `docker ps -a` for individual containers and `docker system df` for the aggregate report | `docker rm` for explicitly selected stopped containers; permanent, explicitly confirmed; images, volumes and build cache remain read-only |
| Virtual-machine data | explicit-selection cleanup shipped; stronger in-use check is a candidate | Recognised standard bundle and disk-image extensions under a folder the reader selects; explicit selection and shutdown confirmation; no hypervisor layout is assumed | System Trash; recoverable; the page says the shutdown confirmation is not a native in-use check |
| General OS, home, and administrator-owned data | out | no product-level ownership evidence | none |

A candidate surface is not a marketing claim. It becomes shipped only when a test
fails if its evidence or its separate-executor boundary regresses. The code boundary
is `crates/worktree-core/src/surface.rs`: it names the surface, its removal
mechanism, and whether it is read-only; a safety-evaluated record also exposes the
common target, logical-size, and safety fields. Each concrete surface owns its own
snapshot, plan, re-check, and executor; a read-only report without a safety verdict
is listed there but does not implement the safety-record trait.

### 1.2 Evidence from a real cleanup

A real 926 GB macOS cleanup in November 2026 produced the constraints below. The
numbers are evidence for the order of work, not product claims.

- A Chrome `code_sign_clone` tree showed 209 GB by logical size and by `du`, but
  deleting it freed about 2 GB. APFS `clonefile` shared extents. Logical bytes are
  never a promise of physical release.
- Removing four old simulator runtimes and two old devices took CoreSimulator from
  about 17 GB to 3.5 GB, while the runtime and devices still in use were kept.
- The largest consumers were `~/Develop` (411 GB), `~/Library` (174 GB),
  `~/.codex` (33 GB), `~/SayAllUpgradeLab` (21 GB), and `~/.dimcode` (16 GB). The
  first is source and projects; the rest mix caches, tool data, and evidence.
- `~/Develop` held about 26 GB of project build output, and package caches
  included uv (7.3 GB) and npm `_npx` (4.8 GB); some were in active use.
- The session raised free space by about 57 GB. `df` and the tools' recorded totals
  did not agree exactly because the machine kept building and because Trash and
  native deletion release space at different times.

The lessons are product rules:

1. Every filesystem size shown is a logical-size estimate. Docker's report stays
   Docker's own mixture of units and is not converted into bytes. Physical release
   is observed only after the Trash is emptied or a native delete completes, never
   inferred from a directory's reported size.
2. Cleanup is chosen per surface, never by a single `du` total. A large logical
   number is a reason to inspect, not a reason to delete.
3. An in-use build or cache is not a cleanup candidate. Recent activity, locks,
   and a native "booted" or "in use" answer are evidence; process-name guessing is
   not.
4. A tool directory is not a cache. Session histories, transcripts, memories,
   credentials, and evidence stores stay out (D34).
5. A native tool API is used only when moving a directory is impossible or unsafe.
   The plan must say that the action is permanent.

### 1.3 Surface priority

This is the order for expanding the product. It is not a release promise; an item
starts when its evidence rule and its regression test are defined.

| Priority | Work | Status | Why | Done when |
|---|---|---|---|---|
| 1 | Surface framework | shipped | A new cleaner must not enter `ProjectSnapshot` or another surface's plan | A generic surface contract has one shipped module and one test that rejects a cross-surface record |
| 2 | Measurement truth across surfaces | shipped for copy and contracts | APFS clones, hard links, compression and deduplication make logical size larger than released space | Every filesystem surface labels logical bytes; Docker displays its own size report rather than a logical-byte promise; no result claims physical release; a native delete reports its own permanent outcome |
| 3 | Simulator runtimes and devices (macOS) | shipped | Large, tool-owned, and currently outside every surface; the real cleanup halved CoreSimulator | `simctl` inventory records booted/in-use state and age; booted, recently used, and unknown-age items are Unsafe; deletion is permanent, explicit, and tested |
| 4 | Agent tool data, tagged caches first | inventory and tagged-cache cleanup shipped | `~/.codex` and `~/.dimcode` are large, but session and evidence data must not be treated as cache | The inventory lists user-selected roots; only a Safe child with a valid `CACHEDIR.TAG` can move to the Trash; sessions are never records |
| 5 | More package-manager caches | shipped | uv and npm `_npx` were large; the existing cache surface already has the right model | The known cache table includes the new official locations and Trash-only re-checks |
| 6 | Container and VM data | narrow cleanup shipped; broader prune and stronger VM checks are candidates | Docker was about 10 GB; a stopped container may hold local data; a VM disk can hold the only copy of its state | Object-level stopped-container removal uses `docker rm` with explicit permanent confirmation; VM removal uses explicit selection, a shutdown acknowledgement, and the system Trash; a native VM in-use check remains open |
| out | Chrome `code_sign_clone`, general OS caches, administrator-owned data | out | Small real release, no safe generic rule, or outside a developer's own permissions | No entry point exists |

### 1.4 Open questions

- How should a tool prove that a directory is a cache when it writes no standard
  marker? Until it does, the surface must be read-only rather than guess from the
  tool's name.
- Should native-deletion surfaces share the existing plan page as a separate
  channel, or get their own confirmation page? They may never share an executor.
- How can a VM's shutdown and in-use state be verified without a vendor-specific
  layout? The first version relies on an explicit shutdown acknowledgement and the
  system Trash; a native hypervisor check remains open.
- How should the result page describe physical release after the user empties the
  Trash, without reading `df` and presenting a noisy number as exact?

---

## 2. Core concept: three safety levels

All cleanup records, on every surface, fall into one of three levels, and the
level is derived from the "reason list", not from an independent score.

| Level | Meaning | UI presentation | Selectable by default |
|---|---|---|---|
| **Safe** (safe to delete) | all checks pass, with positive evidence (the work is in the default branch, the branch ref is kept with only proven-disposable ignored entries, or an artifact is rebuildable and gitignored) | green badge | yes, checked by default |
| **Review** (needs confirmation) | not dangerous, but with uncertain factors (unmerged, recent activity on work not yet in the default branch, read failure) | amber badge | yes, but **not** checked by default; the user must check it explicitly |
| **Unsafe** (must not be deleted) | hits a hard prohibition condition (main working tree, uncommitted changes, credential files, Git-locked, already tracked) | red badge | no, checkbox disabled |

One rule: **the level is determined by the most severe reason in `reasons`**. Wherever the UI displays a level, the reasons must be expandable right next to it.

---

## 3. Information architecture and pages

Fixed left-side navigation + top project bar.

```
Top bar: project path · scan time · three-level counts · [Rescan]
Sidebar: Project / Repositories / Overview / Worktree / Build artifacts / System caches / Build caches / Simulators / Tool data / Containers / Virtual machines / Disk hygiene / Cleanup plan / History / Settings
```

Each new cleanup surface gets its own page and its own snapshot. It does not add
rows to the worktree or artifact pages. A read-only surface has a page but no
cleanup action; a candidate surface has no page until its inventory ships.

Before a scan, project data pages require a completed scan. Surfaces that do not depend on one repository — system caches, simulators, tool data, Docker, and virtual machines — may open directly.

### 1. Welcome / project selection

- Path input field + "Choose folder" (Tauri dialog plugin); supports dragging a folder into the window.
- "Recent projects" card list: path, last scan time, summary of the last result (N items cleanable / X releasable), three-level dots.
- Three capability description cards: read-only scan, verifiable reasons, and the two deletion paths (artifact directories through the Trash, worktrees through Git's worktree API).
- Default behavior on first use: automatically list repositories under common directories such as `~/MySrc`, `~/dev`, `~/Projects`, `~/Code`, as a fallback for "Recent projects".
- An explicit read-only promise: the scan phase writes no files.

### 2. Scan progress

- Stage list (checked off item by item): parse Git worktrees → check each worktree's status → scan build artifacts → find build caches → summarize.
- Each stage shows the currently processed path in real time (single-line scrolling); no progress bar percentage (the number of directories is unknown in advance, and a fake progress bar lies).
- Elapsed time; a "Cancel" button (after canceling, the already-completed portion is still viewable).
- Degradation notice area: worktrees whose check times out or can't be read due to permissions are listed here, with a note that the entry will be judged "unknown".
- Timeout strategy for long-running stages: a per-directory probe timeout plus an overall budget for the whole scan; when the budget is exhausted, stop and truthfully report "not fully scanned", without silently filling in the gaps.

### 2.1 Repositories (workspace discovery)

A developer root such as `~/Develop/Src` is often not itself a Git repository. When the selected folder is not a repository, the app lists the Git repositories below it instead of failing with "not a Git repository". Discovery is read-only, shallow, and does not follow symlinks or generated trees (`node_modules`, `target`, `.build`, `.worktrees`, `DerivedData`, …). It also stops at a directory carrying `CACHEDIR.TAG` and does not descend into dependency stores such as `checkouts` or `SourcePackages`, so a build's third-party package copies are not offered as local repositories.

When the selected path is itself a repository, discovery also searches its parent folder for independent clones whose `origin` remote matches the selected repository. This is automatic: the reader does not have to choose the parent. The match folds `https`, `ssh` and `git@` spellings, ignores other remote names, skips linked worktrees, and never contacts a remote. It is bounded by the same depth and entry limits as workspace discovery, and is skipped when the repository has no `origin`, is a linked worktree, or its parent is too close to the home or filesystem root. The parent folder is the scope; a clone outside that folder is still found by selecting the parent or that clone directly.

This is a launcher for cleanup, not a batch-cleanup mode. The page can scan every listed repository in one action; each scan produces its own `ProjectSnapshot`, and a failure in one repository does not stop the rest. Opening a row shows that repository's ordinary overview and plan, so every worktree verdict remains anchored to its repository's default branch. Selecting one row starts its ordinary scan and does not re-expand the list, and cleanup still requires one confirmed plan per repository. The page shows the path, a worktree count, and a "Scan repository" action, ordered by worktree count descending; an unknown count is listed after measured repositories. A linked worktree found under the root is folded into its main repository: there is one row per Git repository, and the count is that repository's shared worktree list, not a count per discovered root. The main worktree's path is shown when it is inside the root; otherwise one discovered linked worktree represents the family. It never selects or deletes anything itself.

Whole-clone removal is a separate action for the whole repository, not a worktree removal. The overview shows it only when the scan completed, the main worktree is clean and on a branch, the main branch has an upstream and no unpushed commits, the repository has no stash, and every linked worktree is Safe. The action runs the path guard and whitelist on the clone root before it removes anything. It then removes the linked worktrees through Git; if any of those removals is skipped or fails, the main clone is left in place. Only then does the whole clone, including `.git`, move to the {{trash}}. The main worktree is still never a selectable worktree row, and the clone action never enters a cleanup plan or batches two clones.

### 3. Overview

- Three large cards: safe to clean (count + releasable space), needs confirmation (count), must not be deleted (count).
- Main number: **estimated logical size** (the sum of checked Safe + Review items). It is an estimate and is presented as one: items whose size could not be measured contribute nothing to it and are counted separately, so any total that includes one is shown as a lower bound (`≥`). The figure is the sum of file lengths; APFS clone copies, hard links, compression, and deduplication can make the physical release smaller.
- Safe items are selected by default. After a run, the selection is cleared, but the remaining Safe items stay selectable: when nothing is selected, the overview offers "Select all Safe items", which adds them back without clearing any explicit Review selection.
- Two summary lists: the 5 largest worktrees and the 5 largest build artifacts; each row includes a level badge and a one-line primary reason, and clicking jumps to the corresponding page.
- Scan warning area (if any).
- Primary button: "Generate cleanup plan" — disabled with an explanation when nothing is checked.

### 4. Worktree list

Table columns: checkbox / branch / status (clean · dirty N · locked) / Agent / last activity / size / safety level / expand.

Expanded detail panel:

- Full path, short HEAD SHA, whether detached.
- Relationship to upstream: ahead / behind; when there is no upstream, explicitly write "no upstream branch" rather than leaving it blank. Being ahead of the upstream is a **branch** fact: worktree removal keeps the ref, so it is shown as information and only adds `wt.unpushed_branch` at `Review` when the work is not already in the default branch.
- Whether merged into the default branch (the default branch name is displayed and can be changed).
- stash count (a **repository** fact, shown for information and never a reason — `refs/stash` is shared by every worktree and worktree removal does not touch it), untracked file count.
- The inferred owning agent (identify `codex` / `claude` / `cursor` / `aider` / `workbuddy` by path features; when the path has no marker, use the branch name as a fallback; show "unknown" only when neither has a marker). The path is the stronger signal; the branch is a naming convention. This label is informational and never changes a safety verdict.
- Review and Unsafe worktree and artifact rows offer "Show in Finder" / "Show in File Explorer"; opening a location never deletes anything and is available before the decision.
- **Reason list**: one line per reason; green is positive evidence (merged / clean), amber and red are risk items, each followed by its evidence text.

Top: search box + filter (All / Safe / Review / Unsafe / Locked / Unmerged). The list is ordered by size descending, with an unmeasurable size last and the path as a stable tie-breaker.

In the Review filter, rows are grouped by **what removal can lose**, not by a new score:

- **No untracked files**: no uncommitted changes and no untracked files; the Review reasons are branch facts (unmerged, no upstream, or commits not pushed). Branch refs are kept; Git-ignored files inside the directory are removed. One explicit group action may select the group.
- **Has untracked files**: the untracked files are deleted with the directory. The group action is offered only beside the impact text, and the cleanup plan lists every file before execution.
- **Needs an individual look**: recent activity, detached HEAD, an index lock, or a check that did not finish. These rows have no group action and must be selected one by one.

No lane is selected automatically, and an unrecognised Review reason lands in the individual lane. A group action is still a `Review` selection under D12, not a new safety level.

Bottom floating action bar: `N selected · X to free` → "View cleanup plan".

### 5. Build artifacts

- Grouped by owning worktree / project root, collapsible; the group header shows the group's total size. Groups are ordered by measured total size descending.
- Each row: type badge (`node_modules` / `target` / `dist` / `.build` / `.venv` …), relative path, size, file count, last activity time, Git status (ignored / untracked / tracked), safety level.
- Sorting: by size (default) / by last activity, both descending; an unmeasurable value is last.
- Size threshold slider: by default, show only directories larger than 10 MB (small directories are noisy).
- Relationship to worktrees: if the worktree containing an artifact has already been checked for deletion, that artifact row shows "deleted together with the worktree (not recoverable)" and its independent checkbox is automatically cleared, to avoid double-counting size.

### 5.1 System caches

A separate, opt-in page for the caches that do not belong to one repository. It is deliberately not part of `ProjectSnapshot`: a project cleanup must never act on a cache just because both appeared in one scan.

- The inventory covers known cache roots only: on macOS, the user's `~/Library/Caches` children (including unknown owners as `Review`), `~/.cache`, Xcode DerivedData and iOS DeviceSupport, and the standard npm / pnpm / Cargo / SwiftPM / Playwright / Homebrew / uv / pip / Go module caches. The DerivedData root already contains its per-project `SourcePackages` checkouts, so they are counted in that cache rather than listed as a second entry. On Windows it uses `%LOCALAPPDATA%` equivalents for the same package-manager caches; Xcode roots do not exist there.
- A known cache is `Safe` with positive evidence naming the cache kind. A directory under a cache root whose owner is not in the table is `Review` with `af.unknown_cache`; it is never selected automatically. A nested repository, an escaping symlink or a whitelist hit makes it `Unsafe`. A credential-looking file is `af.credentials` at `Review`: a package cache routinely carries third-party fixtures and public certificate material, and the evidence names the file so the reader confirms before selecting it.
- Recent activity is `Review`, not `Safe`. The page tells the reader to close the owning application before selecting a cache.
- The selected cache directories form their own plan object, ordered by size descending, and are moved through the system Trash. The cache executor re-checks path, size and verdict before each move; it does not use the worktree/artifact executor and cannot remove a worktree.
- The page does not read Docker's data directory, CI runner state, Application Support, Downloads or arbitrary `~/Library` content. Those are not cache records and have no safe generic deletion rule.
- Agent tool data is not part of this page. It belongs to the separate surface in §1.1: only a Safe child with a valid `CACHEDIR.TAG` may move to the Trash; session histories and evidence stores never become records.

### 5.2 Build caches

A separate, opt-in page for generated build roots that are not inside a repository and are not one of the known system-cache roots. The normal scan of a folder also looks for build roots under it and, when the reader opened a repository, under its nearby parent folders. A build cache commonly sits beside the repository under the developer root (`design-artifacts`, a shared cache) rather than inside it, so the reader still selects only the repository and does not have to know the cache path. A repository opened from a workspace uses that workspace as the build-cache scope, not the repository directory; a direct repository scan searches the repository and its bounded ancestors. The page opens on that result; a folder picker is offered only when no scan history exists. Discovery is read-only and walks only until it finds directories carrying `CACHEDIR.TAG`. The tag is the evidence: a build tool marked the directory as a cache, and the directory can be recreated. The scanner stops at a tagged root, so its dependency checkouts and build output are one record rather than several.

- A tagged root is a known rebuildable cache. Credentials, recent activity, symlinks and a whitelist hit follow the system-cache rules: a credential-looking file or a recent change is `Review`, a whitelist hit blocks deletion, and an escaping symlink is `Review` as on the system-cache surface. The credential walk skips the reproducible dependency checkouts inside the root (for example SwiftPM's `checkouts`): a publishable test key shipped with Sparkle is part of the generated tree, while a credential-looking file in the build root's own files still needs confirmation.
- A directory without `CACHEDIR.TAG` is not a generated cache and is never listed by this page.
- The selected roots form their own plan object, ordered by size descending, and move through the system Trash. The executor re-checks path, size, safety level and whitelist before each move. It never reads a project plan or project snapshot.
- The selected build caches can be shown as a separate channel on the project cleanup confirmation page. One confirmation therefore covers the project worktrees/artifacts and the discovered build caches, but the executors stay separate: each item is re-checked against its own snapshot, and a cache move never enters a project plan.
- Discovery and execution never read a project snapshot. The page is not a second cleanup model for repositories; it only handles the build roots the user selected.

### 6. Cleanup plan (confirmation page — the most important page in the product)

Split "what will be done" into two channels shown separately, each landing on a concrete command or a concrete path:

**Channel A: remove worktrees**

- Each entry shows: path, branch, and the equivalent Git operation (`git worktree remove <path>`; the app performs it in-process through Git's worktree API).
- Entries are grouped under the same loss headings as the worktree page. A clean `Review` group with more than three entries starts folded under a header that states the count, size, and impact, so a group selection is not expanded into fifty rows; the reader can expand the exact paths. `Safe`, untracked-file, and individual-review groups stay open.
- Entries that need `--force` (untracked files present) are marked separately, and the **list of untracked files that will be force-deleted** is listed line by line — this is what users most need to see.
- Lost worktrees (directory no longer exists) go through `git worktree prune`, with a note that only metadata is cleaned up and no files are touched.
- Undeletable entries do not appear here, but the footer shows "N undeletable items automatically excluded, view".
- Within each loss group, entries are sorted by size descending; an unmeasurable size stays last.

**Channel B: move artifact directories to Trash**

- Each entry shows: path, size, file count, whether recoverable (the Trash is recoverable, with a note on "recovering from the Trash").
- Sorted by size descending; an unmeasurable size stays last.

**Precondition verification (dry run)**

Before execution, walk through each item; if one fails, show the blocking reason at the top rather than erroring out only at execution time:

- Path verification: non-empty absolute path, symlink resolution (including ancestors), reject `..` components, reject system root directories.
- Whitelist match check.
- Duplicate deletion check (a worktree and an artifact inside it are both selected).
- The target still exists and its identity is unchanged (record inode / size when the plan is generated; re-check before execution; if inconsistent, require a rescan).
- Target activity re-check: for a directory judged "safe" when the plan was generated, re-check before execution whether there was new writing within the last 3 days; if it has become active, suspend that item and report it, so a rescan and explicit selection are the confirmation.
- A `Review` item runs only because the reader selected it. The executor re-checks it and runs it only while it is still `Review` and its decision-relevant fields are unchanged; a level change or a field change skips it and reports why. `Unsafe` never runs.

**High-risk confirmation**

- When `--force` appears, or the number of independently deleted items reaches a threshold (default 5), or the estimated reclaimable space in a single run exceeds a threshold (default 10 GB), the user must manually check "I have confirmed the contents listed above". Artifacts that disappear together with a worktree do not count towards the item threshold.
- Optional strong protection (a setting, off by default): the user must type the project directory name into the input field to enable "Execute".

**Export**: export the plan as plain text / JSON, for prior manual review or script-based auditing.

### 7. Execution result

- Per-item results: success / skipped / failed, each with its reason. The table is ordered by size descending, with an unmeasurable size last. A skipped or failed row offers "Show in Finder" so the reader can inspect what remains.
- Summary: **logical bytes in permanently removed worktrees**, **logical bytes waiting in the Trash**, the logical total after emptying the Trash, the number of artifact directories moved, the number of worktrees permanently removed, and the prune result. **Only measured `Ok` bytes count**: an artifact that left together with its worktree was not a separate move, and a skipped or failed item freed nothing. A size that was never measurable is counted as unknown rather than as `0 B`. Moving a directory to the Trash does not free disk space until the Trash is emptied; the result page must say which bytes are recoverable and which are already free. The volume's free space is not read before and after, so nothing here claims to be exact, and the page says that the figures are logical file bytes.
- The summary names the largest remaining items when there are skipped or failed rows (otherwise the largest handled items), so the reader knows what to inspect first.
- Failed items: provide copyable reason text and the corresponding command, for manual handling.
- Action buttons: "Open Trash", "View log", "Rescan".

### 8. History

- Reverse-chronological list: time, action (remove worktree / move to Trash), target path, reason summary, result, size.
- **What the reader did is on the same timeline**, marked as an action rather than a deletion: scans, project switches, the plan as it was generated, exports, settings changes, confirmations. Two records, two files, one list — the reader should not have to know which file holds the answer.
- Filter: All / Worktree / Artifact; supports export.
- A fixed note: the log is recorded only on this machine and is never reported.

### 9. Settings

- **Scan scope**: additional scan paths (one per line), maximum scan depth, per-directory timeout (default 300 s), whole-scan budget.
- **Protection rules**: whitelist paths (matched directories are never deleted under any circumstances), protected branch names (the default branch is auto-detected and displayed by default), agent directories to protect.
- **Decision thresholds**: activity days (default 3), artifact display size threshold (default 10 MB), whether "untracked files" count as unsafe (counts by default).
- **Deletion method**: artifact directories use the system Trash (default and not changeable; no bypass switch). Worktrees are permanently deleted through Git's worktree API; the UI must state this before execution and on the result page.
- Appearance: follow system / light / dark.
- Language: follow system / English / 中文. English is the source locale; the interface follows the system language by default and can be switched manually.

### 10. Disk hygiene

Every other page answers "what can I remove now". This one answers "why did it get this bad, and what makes sure it does not happen again". It is `docs/DISK_HYGIENE.md` made checkable from inside a repository: one row per rule, one finding per broken instance, and the wiring that keeps the rule true afterwards.

- **Rule status**: all 22 rules with one of four states — met, worth fixing, broken, not checked. The count of met rules is the page's headline.
- **Findings, grouped by rule**: each row names the path, says what is wrong in one sentence, shows the evidence the audit actually read (a path, a count, the matching ignore rule, a free-space figure), and gives the one-line fix. Groups are ordered by finding count descending, with severity as the tie-breaker.
- **Accepted exceptions**: a path waived by `.worktree-keep` stays on the page with the date its waiver expires. Hiding it would make a written exception look like compliance.
- **Before the first worktree**: four copyable snippets, each tied to the rule it makes true — the two anchored ignore entries, `WORKTREE_BUILD_CACHE` for pointing a build at its slot, the shell wrapper that makes `git clean -x`/`-X` refuse to run, and the two-command close (`git worktree remove` then delete the slot).
- **What this page cannot see**: the rules no scan can observe from inside one repository (a second clone, `git clean` that already ran, editor indexes, admission decisions) are listed with the audit's own reason, at `not checked` rather than at "met". A page that reported them as passing would be claiming a check that never happened.

The audit never feeds a deletion decision: it holds no checkbox, selects nothing, and `cleanup.rs` does not read it (D24). It is a report about the repository's shape, and the cleanup plan is built from the worktree and artifact records alone.

---

## 4. Data contract

Frontend types stay consistent with the Rust-side `serde` output: enum unit variants serialize to `"Safe" | "Review" | "Unsafe"`, and fields use snake_case.

The existing structures in `crates/worktree-core/src/lib.rs` need additional fields; the signature of `scan_project` is unchanged.

```rust
pub enum SafetyStatus { Safe, Review, Unsafe }

pub enum ReasonCode {          // serializes to strings like "wt.dirty"
    WtDirty,
    // …every emitted code is in the Section 5 decision table; wt.stash is kept
    //   only so that audit logs written before it was withdrawn still render
}

pub struct Reason {
    pub code: ReasonCode,      // stable identifier, serializes to "wt.dirty"
    pub severity: SafetyStatus, // the most severe level this reason leads to
    pub text: String,          // human-readable
    pub evidence: String,      // verifiable evidence: command output summary / count / path; must not be empty
}

pub struct SafetyAssessment {
    pub status: SafetyStatus,  // determined by the most severe entry in reasons
    pub reasons: Vec<Reason>,
}

pub struct WorktreeRecord {
    pub path: String,
    pub branch: Option<String>,
    pub head: Option<String>,          // short SHA
    pub is_main: bool,
    pub is_detached: bool,
    pub is_locked: bool,
    pub is_prunable: bool,             // the directory is gone
    pub dirty_files: u32,
    pub untracked_files: u32,
    pub untracked_file_list: Vec<String>, // listed line by line when --force is needed
    pub ahead: u32,
    pub behind: u32,
    pub has_upstream: bool,
    pub merged_into_default: Option<bool>, // None = cannot determine
    pub stash_count: u32, // repository-wide, measured once per scan; never a reason
    pub last_updated_at: Option<String>,
    pub agent: Option<String>,
    pub size_bytes: Option<u64>,   // None = cannot measure (no permission / timeout)
    pub safety: SafetyAssessment,
}

pub struct ArtifactRecord {
    pub path: String,
    pub kind: String,                  // "node_modules" | "target" | ...
    pub ecosystem: String,             // "node" | "rust" | "python" | ...
    pub project_root: String,
    pub worktree_path: Option<String>, // the owning worktree; Some(root) for the main working tree
    pub size_bytes: Option<u64>,       // None = cannot measure (timeout / no permission / symlink)
    pub file_count: u64,
    pub last_updated_at: Option<String>,
    pub git_ignored: Option<bool>,
    pub git_tracked: Option<bool>,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
    pub safety: SafetyAssessment,
}

pub struct ProjectSnapshot {
    pub schema_version: u32,           // contract version, see Section 10.5
    pub root: String,
    pub scanned_at: String,
    pub default_branch: Option<String>,
    pub worktrees: Vec<WorktreeRecord>,
    pub artifacts: Vec<ArtifactRecord>,
    pub clone_retirement: CloneRetirement, // clone-level readiness; never in a cleanup plan
    pub hygiene: HygieneReport,        // see Section 5.5; never an input to a deletion decision (D24)
    pub warnings: Vec<String>,         // scan degradation notes
}

pub struct CloneRetirement {
    pub eligible: bool,
    pub main_path: String,
    pub linked_worktrees: Vec<String>,
    pub reasons: Vec<Reason>,
}

/// A repository found below a developer root. Discovery scans no worktrees and
/// makes no deletion decision.
pub struct WorkspaceRepository {
    pub path: String,
    pub name: String,
    pub worktree_count: Option<u32>,   // None = Git could not answer
}

pub struct WorkspaceSnapshot {
    pub schema_version: u32,           // WORKSPACE_SCHEMA_VERSION
    pub root: String,
    pub scanned_at: String,
    pub repositories: Vec<WorkspaceRepository>,
    pub warnings: Vec<String>,
}

/// A cache record reuses ArtifactRecord so the safety badge, reasons and size
/// formatting are shared; worktree_path is None and the Git fields are null.
pub struct CacheSnapshot {
    pub schema_version: u32,           // CACHE_SCHEMA_VERSION
    pub scanned_at: String,
    pub records: Vec<ArtifactRecord>,
    pub warnings: Vec<String>,
}
```

`is_prunable` must be distinguished from "the directory exists": `is_prunable` means the Git metadata exists but the working directory is gone.

---

## 5. Check logic

### 5.1 Worktree checks

The data sources are read-only libgit2 calls; the `.git` file format is never parsed:

- the **worktree list** — path, HEAD, branch, `locked`, `prunable`, bare; the first entry is the main working tree.
- the **worktree status** — number of uncommitted changes, number of untracked files, ahead/behind, upstream branch.
- the **merge-base answer** — whether the worktree HEAD is an ancestor of the default branch (0 means yes, 1 means no, anything else means cannot determine).
- the **repository stash list**, read **once per scan** from the repository root. A stash is a repository fact, not a worktree one: `refs/stash` lives in the common Git directory, so every worktree answers with the same list, and worktree removal never touches it. It is carried on the record as a fact and contributes no reason (see §5.1 note).
- The **HEAD commit time** is taken as "last activity". The directory mtime is *not* part of the signal: it moves only when a top-level entry is created, deleted or renamed, not when a file deeper inside is edited, so a bulk touch (indexer, backup, cleanup script) marks a worktree "recent" that nobody worked in — measured: 22 clean-and-merged worktrees with an 8-10-day-old HEAD were downgraded by one such touch. Genuine recent work is already covered by `wt.dirty` / `wt.untracked` / `wt.agent_active`. If the HEAD time cannot be read, `last_updated_at` stays empty and the failure adds `wt.cannot_verify`; a more severe reason still decides the overall level.
- the **untracked file list** — shown when `--force`.
- the **ignored entry list** — `git ls-files --others --ignored --exclude-standard --directory -z`, read for a clean branch candidate. Each top-level entry is proven disposable independently: a Safe artifact record, a verified reproducible nested checkout, Finder's `.DS_Store` metadata file, a zero-byte file, or a directory of those. A name, a non-empty unknown file other than `.DS_Store`, a symlink, another worktree, or an incomplete artifact record is not proof.
- A bounded walk of the worktree root for credential-looking file names. It skips the recognised artifact directories — the artifact scanner's `af.credentials` checks those when it visits them — and the reproducible dependency and build trees such as `.build`, `SourcePackages` and `checkouts`. Passing the walk's time bound, which is the per-directory budget capped at five seconds, produces `wt.cannot_verify`, never a silent pass.

Decision table:

| Reason code | Condition | Level | Evidence text |
|---|---|---|---|
| `wt.main` | is the main working tree | Unsafe | first entry of `git worktree list` |
| `wt.locked` | has `locked` in porcelain | Unsafe | lock reason (if any) |
| `wt.dirty` | uncommitted changes > 0 | Unsafe | `N files with uncommitted changes` |
| `wt.unpushed_branch` | ahead > 0 (known), not merged/absorbed, and `wt.reclaimable_clean` does not replace it | Review | `N commits not pushed to <upstream>; the branch ref is kept when the worktree is removed` |
| `wt.detached` | detached HEAD with no upstream **and** not merged/absorbed | Review | `HEAD is detached` |
| `wt.no_upstream` | no upstream and the work is not in the default branch (neither merged nor absorbed), unless `wt.reclaimable_clean` replaces it | Review | `branch has no upstream and is not merged into main` |
| `wt.unmerged` | not merged into the default branch, unless `wt.reclaimable_clean` replaces it | Review | `not merged into main` |
| `wt.absorbed` | the files this branch changed relative to the merge base hold the same content in the default branch, though the commits are not ancestors of it | Safe (positive) | `the 2 touched file(s) hold the same content in origin/main` |
| `wt.absorbed_content_changed` | **No longer emitted.** The old patch-id answer for a matching patch whose files changed afterwards; retained so older audit logs render | Review (old) | old logs only |
| `wt.untracked` | untracked files > 0 | Review (configurable to Unsafe) | `N untracked files` |
| `wt.credentials` | on a worktree with no tracked changes, a credential-looking file sits outside the artifact, dependency and build directories, and Git does not track it | Unsafe | `<relative path> is inside; deleting the worktree would delete it too` |
| `wt.reproducible_checkout` | a nested Git checkout is clean, ignored by the parent worktree, has a remote-tracking ref, has no commits reachable only from its HEAD/local branches, and has no stash or ignored credential-looking file | Safe (positive) | `<relative path> is clean, ignored by the parent worktree, and its HEAD/local branches are reachable from <remote ref>` |
| `wt.reclaimable_clean` | a clean worktree on a branch ref, not main/locked/detached/prunable, with no dirty or untracked files; every ignored top-level entry is a Safe artifact record, a verified reproducible nested checkout with a `.git` directory, Finder's `.DS_Store` metadata file, a zero-byte file, or a directory of those; no `.git` file, credential, active-lock or incomplete check remains | Safe (positive) | `branch ref <branch> is kept; ignored entries: <evidence>` — replaces `wt.unmerged`, `wt.no_upstream`, `wt.unpushed_branch` and `wt.recent_activity` |
| `wt.recent_activity` | the HEAD commit is newer than the activity window (default 3 days), the worktree is not clean-and-already-in-the-default-branch, and `wt.reclaimable_clean` does not replace it | Review | `last activity: 2 days ago` |
| `wt.agent_active` | a `.git/index.lock` exists in the directory | Review | `index.lock present, possibly in use` |
| `wt.cannot_verify` | any check timed out / no permission / command failed, or the credential walk did not finish | Review | `cannot read status: <reason>` |
| `wt.whitelisted` | matches the user whitelist | Unsafe | `matches whitelist: <rule>` |
| `wt.prunable` | the directory is gone | Safe | `working directory no longer exists, cleaning up metadata only` |
| `wt.merged` | merged into the default branch | Safe (positive) | `merged into main` |
| `wt.clean` | no changes, no untracked files | Safe (positive) | `working tree clean` |
| `cl.eligible` | the clone can be removed: complete worktree scan, clean main worktree, every linked worktree Safe, and no main-worktree blocker | Safe (positive) | `main worktree is clean; N linked worktree(s) are Safe ...` |
| `cl.not_ready` | the clone-level action is blocked, or its main-worktree re-check failed; the evidence names the condition | Review | blocking evidence |
| `cl.stash` | the repository has stash entries, so the whole clone cannot move yet | Review | `N stash entries; the clone cannot move until they are cleared` |
| `cl.no_upstream` | the main branch has no upstream, so no check can confirm that every commit is already on a remote | Review | `cannot verify that the clone contains no unpushed commits` |

`wt.unpushed` is no longer emitted. It was the `Unsafe` code for the same branch fact; worktree removal keeps the branch ref, so the code was a branch fact wearing a worktree verdict. The enum keeps it for audit logs written before this change and never reuses it; `wt.unpushed_branch` is the append-only replacement at `Review`.

The necessary and sufficient condition for **Safe** has two routes. Both require: not the main working tree, not locked, no uncommitted changes, no untracked files, no untracked credential, and no `cannot_verify`.

1. **The work is in the default branch** (`merged_into_default == Some(true)`, or `absorbed_into_default` with the content check agreeing — no `wt.absorbed_content_changed`).
2. **The branch ref is preserved, and nothing else is lost** — `wt.reclaimable_clean`. The worktree has a branch and is not detached or prunable; every ignored top-level entry is independently proven to be a Safe artifact record, a verified reproducible nested checkout, Finder's `.DS_Store` metadata file, a zero-byte file, or a directory containing only those. The branch need not be merged or have an upstream. This route replaces `wt.unmerged`, `wt.no_upstream`, `wt.unpushed_branch` and `wt.recent_activity`; it does not replace dirty, untracked, credential, active-lock or `cannot_verify` reasons. A stash is not a condition: it belongs to the repository and survives removal.

If any required fact is missing, downgrade. `wt.reclaimable_clean` is not a name-based bypass: an artifact directory is accepted only from its own Safe record, and an unknown non-empty entry other than Finder's `.DS_Store`, a symlink, another worktree, or an incomplete artifact record leaves the worktree at `Review`.

**Ahead of the upstream is a branch fact, not a worktree fact.** Worktree removal deletes the directory and keeps every branch ref; the product never runs `git branch -d`. `ahead > 0` therefore says nothing about whether this directory can go. When the work is not in the default branch it is `wt.unpushed_branch` at `Review` — the reader should see the commits, and the branch remains — and when the work is already merged or absorbed it is not emitted at all. This is the same distinction that removed the stash count from the verdict; the stash lives in the common Git directory, and an unpushed commit lives on the branch ref. The old `wt.unpushed` code was `Unsafe` and is retained only for audit logs.

**A recent commit on a clean, already-merged worktree is attention, not risk.** The HEAD time remains the only activity signal (the directory mtime is not used, for the reason above), and `last_updated_at` still carries it to the detail panel. It only becomes a `Review` reason when the worktree is dirty, untracked, or not already in the default branch and not `wt.reclaimable_clean` — the states in which something could still be lost.

**Merged and absorbed are two facts, not one.** `merged_into_default` answers "is this commit an ancestor of the default branch"; `absorbed_into_default` answers "do the files this branch changed hold the same content there", which is a tree comparison over the files the branch touched. A branch that is an ancestor is never also reported as absorbed. Content is the whole absorption answer: a difference — a later revert and an ordinary edit look the same to a tree comparison — is `wt.unmerged` at `Review`, never `Safe`. The old patch-id answer and its `wt.absorbed_content_changed` companion are retained only for audit logs written before the in-process transport. Measured when the content check was introduced: 11 of 33 branches reported `wt.unmerged` were fully absorbed.

**Ignored files are deleted too.** A worktree with no tracked changes can still hold a `.env`, a `production.env`, a signing key, or a local configuration file that Git ignores; worktree removal deletes the directory and those files with it. The artifact channel has `af.credentials` for exactly this reason, so the worktree channel runs the same name table at the root, bounded by time. The table includes `.env`, `.env.*`, and names ending in `.env` such as `production.env`; the last form puts the environment name first and is still a dotenv file. A name that is only a container is decided by its content: a `.pem` blocks when it holds a private key, not when it is a public certificate bundle. A directory named `credentials` is read, not matched by its name. It skips the recognised artifact directories (the artifact scanner checks those) and the reproducible dependency and build trees such as `.build/checkouts`. The walk runs when the worktree has no tracked changes; a dirty worktree is already `Unsafe`, and walking it would only add cost. A hit is `Unsafe`; a partial walk is `Review`. An absent file after a full walk is the only pass. A credential-looking file that Git tracks is not a worktree loss — it is in the repository — so it does not block the directory removal.

**A nested checkout is not a credential just because of its name.** A worktree can contain an ignored nested Git checkout, usually a local dependency copy. When that checkout is clean, ignored by the parent, has a remote-tracking ref, has no commits reachable only from its own HEAD or local branches, and has no stash or ignored credential-looking file, the positive `wt.reproducible_checkout` reason is recorded and the credential walk does not descend into it. The evidence names the nested path and the remote ref; the rule is based on Git facts, not a project-specific directory name such as `.private-dependencies`. If any fact is missing or unreadable, the existing credential rule still applies: an untracked `.env.example` there remains a Review or Unsafe decision, never a silent pass (D3).

**A clean branch does not need to be merged when everything left is replaceable.** The `wt.reclaimable_clean` route exists because worktree removal preserves the branch ref: deleting a clean checkout of an unmerged branch loses the checkout, not the commits. The remaining question is what Git-ignored files disappear with the directory. The rule answers it from evidence, not from a directory name. A recognised artifact name is accepted only when its own artifact record is Safe, so a tracked file, hand-written content, a credential, a nested repository, a symlink, recent writes, or a failed check still blocks promotion. The HEAD commit's own `wt.recent_activity` is replaced by the new reason; an artifact's recent-writes Review is not. A nested checkout is accepted only after `wt.reproducible_checkout` verifies it, and only when its `.git` marker is a directory; a `.git` file (a linked worktree or a submodule) is not auto-promoted because the directory may belong to another checkout. Finder's `.DS_Store` is the one non-empty file accepted by name: it records a view, not project content. The rule is exact and applies only to a regular file; a directory or symlink with that name is not accepted. An unknown entry is accepted only when it is empty or contains only empty files/directories; another worktree, including one under `.worktrees/`, is always protected. The ignored-entry walk is bounded; passing the bound adds `wt.cannot_verify`, never a pass. The whole rule is run again in the executor with a fresh artifact scan, so a new non-empty ignored file cannot ride a stale Safe plan.

**A deleted upstream does not hide the file counts.** Git omits `# branch.ab` when the upstream ref is gone, and ahead/behind are then unknown; the changed and untracked entries are still printed. The check reads those counts and reports `wt.dirty` / `wt.untracked` from them. The unknown ahead/behind adds `wt.cannot_verify` only when the work is not already merged or absorbed; a clean worktree whose work is in the default branch is not downgraded for an upstream that no longer exists.

**Stash is deliberately absent from this table.** It was a Review row (`wt.stash`), and it was wrong: `refs/stash` lives in the common Git directory, so all worktrees of a repository report the same list, and worktree removal never touches it. One stash in a repository therefore downgraded every clean worktree it had — measured on a 109-worktree repository, 48 of 48 clean-and-merged worktrees, none of which would have lost anything. The count stays on the record as a fact the detail panel shows; it can no longer move a verdict. The code `wt.stash` is no longer emitted and must not be reused for another meaning (audit logs written before this change still render it).

**It is not allowed to treat `merged_into_default == None` (cannot determine) as merged.**

### 5.2 Build artifact checks

The artifact type list is grouped by ecosystem (editable in settings):

- Node / JS: `node_modules`, `dist`, `build`, `.next`, `.nuxt`, `.output`, `.turbo`, `.parcel-cache`, `.angular`, `.svelte-kit`, `.astro`, `.expo`, `coverage`
- Rust / system: `target`, `.build`
- Python: `venv`, `.venv`, `__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.nox`
- JVM: `build`, `.gradle`, `obj`
- Mobile: `DerivedData`, `Pods`, `.cxx`, `.dart_tool`
- Other: `vendor`, `.zig-cache`, `zig-out`, `.terragrunt-cache`, `bin` (requires .NET context evidence)

Decision table:

| Reason code | Condition | Level | Evidence text |
|---|---|---|---|
| `af.git_tracked` | files tracked by git exist in the directory | Unsafe | `N files committed to the repository, not a pure artifact` |
| `af.nested_git` | a nested `.git` exists in the directory | Unsafe | `the directory contains a standalone repository` |
| `af.authored_content` | a directory with a generic name such as `dist/` holds files that are neither tracked nor ignored | Unsafe | `N files inside are neither tracked by Git nor ignored; they look like authored content` |
| `af.credentials` | a credential-looking file (`.env`, `production.env`, `id_rsa`, a `*.pem` holding a private key, `credentials.json`, …) sits anywhere inside the directory, at any depth | Unsafe | `<relative path> is inside; deleting the directory would delete it too` |
| `af.symlink_outside` | the directory is a symlink and points outside the project root | Unsafe | `points to <target path>` |
| `af.whitelisted` | matches the whitelist | Unsafe | `matches whitelist: <rule>` |
| `af.recent_activity` | a write occurred within the activity window (default 3 days) | Review | `last activity: 2 days ago` |
| `af.cannot_verify` | a Git call failed, or the size computation or directory listing did not complete, or the credential walk hit its entry bound | Review | `could not complete the check` |
| `af.empty` | the directory contains no files **and the size measurement completed** — an unmeasurable directory also reports a file count of zero, and "could not measure" is not "empty" | Safe (positive) | `it contains no files` |
| `af.git_ignored` | the directory as a whole is ignored by gitignore | Safe (positive) | `ignored by .gitignore` |
| `af.rebuildable` | matches a known rebuildable artifact type, with a build manifest at or above the directory and inside the project | Safe (positive) | `can be rebuilt via npm install / cargo build` |
| `af.unknown_cache` | a directory under a known system-cache root whose owner is not in the cache table | Review | `cache owner not recognised; confirm its owner before removing it` |

The necessary and sufficient condition for **Safe**: matches a rebuildable type, is gitignore-ignored or untracked, has no tracked files, no nested repository, no credential files, is not an out-of-bounds symlink, had no writes within the recent activity period, and the checks completed fully. Rebuildability is proven by a manifest at or above the artifact and inside the project: a package manifest in a monorepo subdirectory counts, while a manifest above the project root does not.

**Key counterexample (must be written into the tests)**: a directory named `build/` must never be deleted if it contains files tracked by git — some projects commit build artifacts into the repository, so deleting it is losing source code. An artifact name is only a "candidate", not a "criterion."

Also: the artifact directory itself must never be treated as a "project root" and expanded for scanning. Treating `node_modules` as a project root would delete the package's internal `dist/`, leaving a state where "npm thinks the dependency tree is intact but the package is actually broken", and recovery requires re-installing over the network. This must be hard-excluded in worktree boundary detection.

**Each worktree is walked once, from its own root.** The layout this tool runs in puts every worktree inside the main one (`<repo>/.worktree/<name>`), so a walk that starts at the main root reaches all of them. Walking into it reported every artifact a second time, under the parent's spelling of the path and with the parent recorded as its owner: the plan then listed one directory twice, counted its size twice, and the run moved it once while logging "vanished" for the entry behind it — one clean directory, two contradictory lines. The walk now refuses to enter another worktree's root, and a root named twice is walked once. Dropping that rule would resurface as a doubled total rather than as a visible failure.

**The credential walk is bounded by time, and running out is a review rather than a pass.** The check descends into the directory rather than reading only its top level, because a secret is as ordinary in `config/` as in the directory itself. It gets half of `per_dir_timeout`, because it is a second pass over a tree the size walk has already read. Running out produces `af.cannot_verify` at `Review` with the count it reached, and never "nothing found": a partial walk has not established that the directory is clean.

An entry count is the wrong bound, and was one: set to cover "an ordinary dependency tree" at 50,000, it sat below the 138,857- and 237,522-entry `node_modules` on the development machine, so those reported `could not complete the check`, were skipped at execution, and the result page showed a column of unexplained skips. **Measured**, walking every entry: 5,786 entries in 76ms, 49,913 in 795ms, 138,857 in 859ms, 237,522 in 1.63s — entry count never tracked cost. The count survives only as a ceiling of 1,000,000 for a pathological tree, far above anything real.

### 5.3 Simulator, Docker, and tool-data checks

The native and tool-data surfaces use their own reason families; they never enter
the worktree or artifact decision tables.

**Simulator (`sim.*`)**

| Reason code | Condition | Level | Evidence text |
|---|---|---|---|
| `sim.rebuildable` | an available runtime has no associated devices and is not internal | Safe (positive) | `no device references it; Apple can download the runtime again` |
| `sim.unavailable` | the runtime or device reports `isAvailable=false` | Review | `xcrun reports isAvailable=false` |
| `sim.internal` | the runtime reports `isInternal=true` | Unsafe | `xcrun reports isInternal; it is not a normal cleanup candidate` |
| `sim.in_use` | a device, or a runtime with a device, is booted | Unsafe | `N booted device(s) reference this runtime` / `xcrun reports state=Booted` |
| `sim.devices_present` | a runtime has associated devices | Review | `N device(s) reference it; their data may become unusable` |
| `sim.device_data` | every device may hold local app state | Review | `simctl data can contain app data that is not in a repository` |
| `sim.recent_activity` | the newest device use is within the 30-day idle window | Unsafe | `last used N days ago` |
| `sim.unknown_age` | `simctl` reports no usable `lastUsedAt` for at least one associated device | Unsafe | `at least one device has no usable lastUsedAt; idleness cannot be established` |
| `sim.whitelisted` | the runtime bundle or device path matches the whitelist | Unsafe | `matches the whitelist rule <rule>` |
| `sim.cannot_verify` | the inventory or a size measurement is incomplete | Review | `could not complete the check` |

**Docker containers (`dk.*`)**

| Reason code | Condition | Level | Evidence text |
|---|---|---|---|
| `dk.stopped` | `docker ps -a` reports `State=exited`, `created`, or `dead` | Review | `Docker reports state=exited; its writable layer is not an image` |
| `dk.running` | `docker ps -a` reports `State=running`, `paused`, or `restarting` | Unsafe | `Docker reports state=running` |

**Tool data**

Tool data reuses the artifact family with different evidence. A child is
`af.rebuildable` at `Safe` only when its `CACHEDIR.TAG` carries the standard
signature. Without that signature it is `af.unknown_cache` at `Review`.
`af.recent_activity`, `af.cannot_verify`, and `af.whitelisted` apply to a tagged
child as they do to a cache. The executor re-reads the child and requires
`Safe`; a plan that claims `Review` is refused.

### 5.4 Fail closed

Any failure during the scan must raise the level, never lower it:

| Failure case | Handling |
|---|---|
| git command timed out / non-zero exit | add `wt.cannot_verify` at `Review`; a more severe reason still decides the overall level |
| upstream ref gone, so `# branch.ab` is absent | read the changed and untracked counts from the same output; ahead/behind are unknown, and `wt.cannot_verify` is added only when the work is not already merged or absorbed |
| worktree credential walk hit its time bound or could not list a directory | add `wt.cannot_verify` at `Review`; a partial walk never passes |
| no permission to read a directory | record the size as unknown (show `unknown` instead of `0`), add `af.cannot_verify` |
| size measurement timed out | show `≥ X MB (scan incomplete)`, add `af.cannot_verify` |
| failed to determine the default branch | `merged_into_default = None`; all entries that depend on merge status are judged `Review` unless a more severe reason decides otherwise |

### 5.5 Disk hygiene audit

A second, independent pass over the same scan results, checking the policy in `docs/DISK_HYGIENE.md`: where worktrees live, how they are named, how long they live, where build output goes, what the volume has left. It reuses the worktree and artifact records the scan already built and asks only two further questions (the repository's ignore rules for the two declared paths, and free space), so it costs one extra directory walk per cache slot rather than a second scan.

What it reads for each rule is a table in `docs/DISK_HYGIENE.md` §8, kept next to the policy it implements, and a test fails when the two drift apart.

```rust
pub enum HygieneRule { L1, L2, L3, L4, L5, L6, L7, T1, T2, T3, T4, T5,
                       B1, B11 /* "B1.1" */, B2, B3, B4, B5, Q1, Q2, Q3, X1 }

pub enum HygieneLevel { Ok, Advisory, Violation, Unknown }   // serializes lowercase

pub struct HygieneFinding {
    pub rule: HygieneRule,
    pub level: HygieneLevel,
    pub subject: String,                    // the path or name the finding is about
    pub evidence: String,                   // what the audit read: a path, a count, a command's output
    pub args: BTreeMap<String, DetailArg>,  // the situation, plus the raw values its sentence needs
    pub waived_until: Option<String>,       // set when .worktree-keep accepts this path until that date
}

pub struct HygieneRuleStatus { pub rule: HygieneRule, pub level: HygieneLevel, pub findings: u32 }

pub struct HygieneReport {
    pub rules: Vec<HygieneRuleStatus>,      // all 22, in policy order
    pub findings: Vec<HygieneFinding>,      // violations, then advisories, then the unobservable ones
    pub warnings: Vec<String>,
}
```

Three properties are part of the contract rather than the implementation:

- **A rule's level is its worst finding.** `Ok` means a check ran and found nothing; it is never the default. The seven rules no scan can observe from inside one repository (L2, L6, L7, T5, B3, B4, Q3) report `Unknown` with a `not_checkable` finding and their reason, because D3's "unknown is never safe" applies to a policy report exactly as it applies to a deletion verdict.
- **A failing check raises the level of the rule it touches, never lowers it.** A slot whose size cannot be read is reported as unmeasurable, not as 0 bytes; a worktree whose creation time cannot be read makes T4 `Unknown` rather than met.
- **`args` carries raw numbers, not formatted ones.** A byte count arrives as a number and the front end decides how it reads — which is also what lets one number be `1.29 GB` on an English screen and a different unit on a Chinese one; a size spelled in Rust would freeze one language into the other's screen.

`.worktree-keep` accepts a path for a stated rule set until a stated date. An accepted finding keeps its record and its evidence and turns `Ok`, with the date on the page: an exception is on the record, not invisible.

---

## 6. Cleanup logic

### 6.1 Execution order and deduplication

1. **Remove worktrees first, then handle artifacts.** Artifacts inside a worktree checked for deletion are not deleted separately — worktree removal already removes the entire directory.
2. Deduplication is done when the plan is generated: any artifact inside a "worktree to be removed" is moved out of the Trash channel and labeled "deleted together with the worktree (not recoverable)" in the UI, with its size counted only once.
3. Serial execution, no concurrent deletion; each item's result is recorded independently, so a single failure doesn't affect the rest.

### 6.2 Worktree removal

- Clean and merged: remove the worktree through Git's worktree API (gix).
- Untracked files present: remove the worktree with the force path, and the untracked file list must have been shown line by line on the confirmation page; force is used only after the user confirms.
- Directory already gone: prune through libgit2's worktree API, cleaning up only the `.git/worktrees/<name>` metadata.
- After removal, always prune once to finish up and clean up leftover metadata.
- **A removal that leaves a directory behind says so.** The worktree removal can report success while a directory whose remaining entries are reparse points it does not follow — a pnpm `node_modules` is a stack of them — survives that pass. The directory is no longer a worktree (the metadata is pruned with it), so the result line reads `worktree.remnants` instead of `worktree.removed`, and the next scan reports what is left inside. The leftover itself stays Git's business: the tool never deletes it with a raw delete.
- **Do not call `rm -rf`**. When removal fails, keep the original directory and truthfully report the failure; do not fall back to a brute-force delete.

### 6.3 Artifact deletion: system Trash

- macOS fallback chain (try in order; move to the next tier only when the previous one fails):
  1. `/usr/bin/trash` (if present).
  2. Atomic overwrite-free rename into the Trash directory on the same volume (no cross-volume; when the volume differs, downgrade to the next tier).
  3. Finder AppleScript as a last resort.
  - Each step has a 30-second timeout; if any step times out or fails, record the reason and try the next tier; if all three tiers fail, report failure — never delete permanently.
- Windows: call the Recycle Bin API (`SHFileOperation` / `IFileOperation`), not `Remove-Item -Force` directly.
- Verify the path once before and once after deletion, to prevent the target from being swapped out between verification and deletion.

### 6.4 Path verification (the single entry point for all deletion actions)

Any deletion action must pass the following in order:

1. The path is non-empty and absolute.
2. If the path itself is a symlink, resolve the target and re-verify the target.
3. If any **ancestor** of the path is a symlink, resolve it and re-verify (used only to tighten, never to loosen).
4. Reject a `..` appearing as a complete path component.
5. Reject paths containing control characters, and — on Windows — a path component that platform would read as a different name: one ending in a dot or a space (Win32 strips it), one containing a colon (an alternate data stream), or a device name such as `NUL`, `CON`, `COM1` or `LPT1` (reserved in every directory). NTFS keeps such names when they arrive through `\\?\` or from WSL, so a directory listing can hand one to the delete call while Win32 opens something else.
6. After normalization, reject system and top-level roots: `/`, `/bin`, `/sbin`, `/usr` (except `/usr/local`), `/System`, `/etc`, `/var/db`, `/Applications`, `/Library`, `/Volumes`, `/Users`, and the user's home directory itself; on Windows, the corresponding `C:\`, `%WINDIR%`, `%ProgramFiles%`, and the user directory itself. Two properties of this check are part of it, both added after they were found to be missing:

   - **The comparison ignores case on platforms whose filesystems do**, and every entry whose parent is a symlink is listed under both spellings (`/var/db` and `/private/var/db`). `realpath` does not correct the case of a name it passes through, so `/SYSTEM/Library/CoreServices` reached the same directory as `/System/Library/CoreServices` and was accepted; one spelling of one directory had two answers, and the canonical one was wrong. Folding can only add refusals.
   - **The home directory is matched by identity as well as by spelling** (on Unix, by device and inode), so a link to it is refused as the home directory. A second route to the same directory is invisible to a string comparison, and the symlink checks do not cover it: the link sits above the scan root, which is the user's own choice of root.
7. Reject an empty path that would make the parent directory become a variable after deletion (if the concatenated path equals the expected parent directory, reject).
8. Whitelist check.

Item 6 also guards against accidents such as "a variable being empty during concatenation causing the path to collapse to the parent directory".

### 6.5 Pre-execution re-check (guarding against time-of-check/time-of-use gaps)

- The plan records each target's identity (path + size + modification time, optionally inode).
- Re-check the identity before execution; if it doesn't match, skip the item and require a rescan.
- For artifacts at the "Safe" level, re-run the activity check once before execution; if it has become active, suspend the item and hand it back to the user for confirmation.

**Initial scan / re-check consistency.** The scan and the re-check apply the same rules. If their verdicts disagree on more than **10%** of the records both passes judge, that is a defect in the initial scan: the scan logic is corrected, not the user blocked or asked to resolve it. `Review` → `Review` is agreement; only a changed verdict counts. The 10% is a quality bar for the scanner, not a runtime gate on the cleanup.

**What this guarantees, and what it does not.** The re-check closes the gap between planning and execution for the facts the plan was built from — the path, the size, the modification time, the level, and the activity window. It does not, and cannot, close the window between the re-check and the system call itself. In that window two things are outside our control, and the contract states them rather than implying otherwise:

- **A leaf swapped for a symlink is moved as the link.** Both backends resolve the parent and act on the final name, so the link is what leaves; the directory it points at is untouched. This is a property of the backend we call, and moving a link is the intended behaviour for an artifact that is itself one.
- **A parent directory replaced in that window is not detected.** The validated path names a location, not an object, and a rename of the parent between validation and the move is invisible to us. What limits the damage is that the target must still be a `Safe` item at a path the user selected, and that directories go to the Trash rather than being destroyed.

### 6.6 Logging and traceability

- Each operation appends one local log entry: time, action, target path, reason summary, executed command, result, freed size, recoverable location.
- **The plan is recorded too, once per plan.** `plan.generated` is written when the reader opens the plan page with a non-empty plan — the moment they stop assembling and start reading — and carries the worktree count, the artifact count and the total the page showed. Reopening an unchanged plan is not a second record; a changed selection is a new plan. `plan.exported` records a plan that left the app as JSON. Without them the log can say what was deleted but not what the run promised, and the two together are what makes a cleanup reviewable afterwards.
- The log location varies by platform: on macOS `~/Library/Logs/Worktree Cleaner/operations.log`, on Windows `%LOCALAPPDATA%\Worktree Cleaner\logs\`.
- Logs are written only to this machine; no network, no reporting; settings offer "Clear log".
- The history page reads this log; failed entries are written too, for later troubleshooting.

---

## 7. Boundaries and non-goals

- **No permanent deletion of artifact directories**, and no switch to bypass the Trash. Worktrees are permanently removed through Git's worktree API. Simulator runtimes and stopped Docker containers use their native APIs and are permanent by nature; each surface is defined in §1.1 and the plan says so before execution. No ad-hoc permanent-delete path exists.
- **Never delete the main working tree in place**, even if it looks clean. The only way a main working tree leaves is the separate whole-clone removal action, which moves the whole clone to the Trash after every linked worktree is Safe.
- **Never execute cleanup automatically**; scanning and cleanup are always two explicit steps.
- **Not a general disk cleaner.** No Documents, Photos, Downloads, installers, arbitrary `~/Library` content, Application Support, system caches, Time Machine snapshots, or administrator-owned assets. Tool-data cleanup is limited to a Safe child with a valid `CACHEDIR.TAG`; Docker cleanup is limited to explicitly selected stopped containers; VM cleanup is limited to explicitly selected bundles or disk images with a shutdown acknowledgement. Unknown tool rows, Docker images/volumes/build cache, and unselected VMs remain inventory only.
- **No cleaning of agent sessions or evidence.** Histories, transcripts, memories, logs, credentials, and user documents are never cache records, even under a tool's directory. Only a cache subdirectory with surface evidence may be listed.
- **No guessing from a vendor layout.** The core must not require an agent's or tool's private directory names. Unknown tool data is reported as unknown or `Review`, never selected automatically.
- **No cross-surface batch cleanup.** Each surface has its own plan, re-check, and executor. The UI may show separate channels in one confirmation, but it never merges their records or lets one executor act on another surface's items.
- **No modifying repository contents**: apart from the worktree removal / prune API and moving an eligible whole clone to the Trash, no write to the repository is executed; no automatic `git branch -d`, no automatic push.
- **No judging "whether this branch is still needed"**: report only verifiable facts (unmerged, the branch's upstream state, how many days idle) and leave the conclusion to the user.
- No multi-project or cross-surface batch cleanup; the workspace page can scan every discovered repository, but each repository keeps its own snapshot and cleanup plan. A clone can be removed only as one whole-clone action; two clones are never moved together. Worktrees are still removed only through Git's worktree API.

---

## 8. Delivery order

| Phase | Content | Completion marker |
|---|---|---|
| P0 | worktree-core path verifier + reason code model + worktree checks | unit tests cover every `wt.*` reason code in the decision table; the fuzzing corpus is rejected in full |
| P1 | artifact scanning + boundary detection (including the "artifact is not a project root" counterexample test) | the case with a git-tracked file inside `build/` is judged Unsafe |
| P2 | CLI skeleton + snapshot JSON contract (`scan --json`) | the output conforms to the contract and passes schema validation; the repository has no changes after the scan |
| P3 | read-only report web page (Form A) | the single-file web page opens with no network; the data matches the JSON item by item; the page has no deletion entry point whatsoever |
| P4 | local cleanup execution + logging (the execution side of Form A) | on a real macOS machine, deleted artifact directories can be put back from the Trash; worktree removal is reported as permanent and `git worktree list` shows no leftovers |
| P5 | local daemon + browser UI (Form B) | binds only to 127.0.0.1; requests without a token and cross-origin requests are rejected |
| P6 | wrap-up: settings persistence, history, export, Tauri desktop shell (optional) | settings survive a restart; history comes from the real operation log |

The definitions of the delivery forms and the responsibilities of each form are in Section 10; the executable acceptance criteria for each phase are in Section 5 of `docs/DEV_CONTRACT.md`.

The cleanup paths in §1.1 are not part of P0–P6. Each one starts a separate
proposal and phase when it is approved; adding a surface never reopens the
worktree, artifact, or cache decision tables. The surface framework, the simulator
surface, the tool-data tagged-cache cleanup, the expanded package-cache table, the
Docker stopped-container cleanup and aggregate report, and the explicit VM Trash
cleanup are implemented in the current desktop build. Broader Docker prune and a
native VM in-use check remain candidates.

These pages were built as a prototype covering only look and interaction, and that description no longer holds: the desktop shell runs the real scanner and the real executor over Tauri IPC, and `src/mock/` survives only for the browser preview, where every page using it is labelled as sample data. The Form A phase still switches the data source to a snapshot JSON dragged in by the user, and the Form B phase to HTTP requests.

The same pages are reused as the Form C desktop shell. There the data source is the Tauri IPC command backed by `worktree-core::scan_project`, and `src/mock/` serves only the browser preview, where it is always labelled as sample data.

---

## 9. UI prototype file inventory

The prototype has been implemented per this plan as directly runnable Vue 3 pages; in a plain browser all data comes from `src/mock/snapshot.ts`, while the Form C desktop shell reads real scan results over Tauri IPC and writes the operation log to disk.

```
src/
  App.vue                    shell: sidebar navigation + top project bar + view switching
  state.ts                   state and plan generation: view routing, selection set, cleanup plan, execution, history
  types.ts                   types aligned with the Rust serde output (including SafetyStatus / Reason / record structures)
  format.ts                  size, time, and path display
  styles.css                 design tokens and component styles (light / dark sets)
  mock/snapshot.ts           sample data: worktrees, artifacts, caches, simulators, tool data, Docker and VM reports, a hygiene audit, history records, settings defaults
  components/
    SafetyBadge.vue          three-level safety badge
    ReasonList.vue           reason list (sorted by severity, with evidence lines)
    StatCard.vue             statistic card
  views/
    WelcomeView.vue          welcome / project selection
    ScanningView.vue         scan progress and degradation notices
    WorkspaceView.vue        repository discovery for a non-repository developer root
    OverviewView.vue         overview
    WorktreesView.vue        worktree list and expanded detail
    ArtifactsView.vue        build artifacts (grouped by worktree, size threshold, sorting)
    CacheView.vue            separate system-cache inventory, cache plan and result
    BuildCachesView.vue      tagged build-cache inventory and plan
    SimulatorView.vue        native simulator inventory, permanent plan and result
    ToolDataView.vue         tool-data inventory and tagged-cache cleanup
    ContainerView.vue        Docker aggregate report and stopped-container cleanup
    VirtualMachineView.vue   VM inventory and explicit Trash cleanup
    HygieneView.vue          disk hygiene: rule status, findings by rule, accepted exceptions, the wiring that prevents a recurrence
    CleanupPlanView.vue      cleanup plan and confirmation (Channel A / Channel B / preconditions / export)
    RetireCloneView.vue      whole-clone retirement confirmation
    ResultView.vue           execution result
    HistoryView.vue          history log
    SettingsView.vue         settings, including the CLI install and agent-skill copy card
```

The CLI and skill live beside the crates:
- `crates/worktree-cli/` — the `wtc` command-line adapter and CLI installer
- `skills/worktree-cleaner/SKILL.md` — the single-source agent skill

The sample data deliberately covers every decision branch in the plan: the main working tree, a merged clean worktree, a worktree with uncommitted changes, a worktree that is unmerged and had activity within the last 3 days, a locked worktree, a worktree whose directory is gone, a git-tracked `build/`, a symlink pointing outside the project, and a `.nuxt` that times out during the scan.

Three ways to preview locally:

1. **Zero-dependency single file**: `dist/preview.html`, with CSS and JS already inlined; double-click to open it in a browser, no server needed.
2. **Dev mode**: run `pnpm dev` after `pnpm install`; default address `http://localhost:2430`, with hot reload.
3. **Regular build**: `pnpm build` (output in `dist/`, must be accessed over HTTP; double-clicking directly fails to load resources due to the file:// CORS restriction).

`dist/` is the build output directory; the single-file version is generated by inlining the build output and must be regenerated when the source changes (`pnpm build:preview`).

---

## 10. Delivery forms and roadmap

### 10.1 Conclusion

The core functionality cannot be accomplished in a pure browser, so there is no "pure web version". Three delivery forms are defined, to be pursued in order:

| Form | Description | Order |
|---|---|---|
| **A · read-only report** | a local CLI produces `snapshot.json`; a static web page is dragged in for viewing and decisions; the page never deletes any file | first |
| **B · local daemon + browser** | a local process listens on `127.0.0.1` and exposes an interface; the same web page, once connected over HTTP, gains execution capability | after A |
| **C · Tauri desktop shell** | a double-click-to-use desktop shell that internally reuses the same core and services | optional, last |

**Not doing**: a hosted SaaS form. Sending local repository paths, branch names, and unpushed commit information to the cloud directly conflicts with "logs are written only locally, no network" and with the product positioning; moreover, the deletion action must happen locally in any case.

### 10.2 Why a pure browser is not viable

1. **Cannot execute `git`**: the worktree list, merge status, and unpushed commit count are unavailable — all the base data the decision table depends on is missing, and the product would degenerate into "delete by directory name", exactly the approach this product explicitly rejects.
2. **Cannot write to the system Trash**: browsers have no Recycle Bin API, directly violating "directory deletion goes only through the Trash".
3. **`File System Access API` is not a solution**: only Chromium-based browsers support it; `removeEntry()` is permanent deletion with no Recycle Bin; obtaining worktree information would require rewriting git reading in JS (parsing `.git`, loose objects, and packfiles), which is both extremely costly and violates "do not parse the internal `.git` format"; and directory handles require the user to re-authorize every session.
4. **A web page cannot launch a local process**, and therefore cannot spin up a local service on its own.

### 10.3 Form A · read-only report

- **Data source**: the `snapshot.json` output by `wtc scan --json <path>`.
- **Web page capabilities**: display three levels and reasons, filter, sort, size threshold, export the cleanup plan JSON. **Contains no deletion or write capability whatsoever.**
- **Differences from the UI prototype**: on the overview page and the plan page, "Execute cleanup" is replaced with "Export plan"; items in settings related to execution (strong protection, confirmation thresholds) serve only as plan export parameters, not as executable switches.
- **Delivery form**: a single-file HTML (assets inlined), openable with no network and no server. All data is provided by the user, so it can be hosted directly as a public page without leaking any information.
- **Typical uses**: manual review before cleanup; sending audit results to others; producing a snapshot as a build artifact in CI.

### 10.4 Form B · local daemon + browser

- A local process listens on `127.0.0.1` and exposes three endpoints, `scan` / `plan` / `execute`; opening the local address in a browser gives access to the same interface.
- **Reuse**: `worktree-core` is unchanged down to a single line; the Form A web page only switches its data source from "dragged-in JSON" to HTTP requests.
- **Security requirements** (all must be met; see D19 in `DEV_CONTRACT.md`): bind only to `127.0.0.1`; generate a random token on every start; strictly validate `Origin` and `Host` to prevent DNS rebinding; do not use CORS wildcards; destructive endpoints still require a secondary in-UI confirmation in addition to the token.
- **Cost**: the user must start the process themselves once (or configure auto-start at login). This is the only experience loss compared with Form C.

### 10.5 snapshot JSON contract

`snapshot.json` is the only interface between the CLI and the web page and must carry a version number:

```json
{
  "schema_version": 4,
  "root": "/Users/andy/MySrc/remote-mic-app",
  "scanned_at": "2026-10-11T09:12:00Z",
  "default_branch": "main",
  "worktrees": [],
  "artifacts": [],
  "clone_retirement": {
    "eligible": false,
    "main_path": "/Users/andy/MySrc/remote-mic-app",
    "linked_worktrees": [],
    "reasons": []
  },
  "hygiene": { "rules": [], "findings": [], "warnings": [] },
  "warnings": []
}
```

- The web page can read a `schema_version` equal to or lower than the one it supports; on encountering a higher version, it must clearly warn "the viewer needs to be upgraded" and must not guess at fields.
- The remaining fields map one-to-one to `ProjectSnapshot` in `src/types.ts`.

### 10.6 How Form C is distributed, and how it updates itself

Form C is the form that ships. Two rules make it installable by anybody, without
a development environment:

1. **One download, no prerequisites.** macOS gets a `.dmg` with a universal
   application inside; Windows gets one NSIS installer for the current user. A
   separate MSIX build is submitted to Microsoft Store, where the Store installs
   and updates it. The Windows builds carry the WebView2 bootstrapper or use the
   Evergreen runtime; there is no separate runtime to keep up to date and no
   server to run. Git is linked in (libgit2 for reads and gix for worktree
   removal), so there is no `git` program and no Xcode Command Line Tools
   requirement.
2. **The application updates itself.** At launch it checks the project's own
   release page once, and if a newer version exists it says which version it
   found and offers the download and the restart. Every published artifact is
   signed, and the signature is verified against a public key inside the
   application, so an artifact that does not verify is refused rather than
   installed.

Microsoft Store installs and updates the MSIX package, so the Store build makes
no update request and is not covered by D25; the direct build keeps D25. The
Mac App Store build is also store-managed. There is no NSIS Store installer.

The build-time channel is `direct`, `mas` or `microsoft-store`. Direct checks
the GitHub feed; the Mac App Store and Microsoft Store MSIX builds make no
update request and are updated by their store. The channel is baked into the
bundle, not chosen at runtime. `docs/DISTRIBUTION.md` has the build and secret
split; D33 records the decision.

The update check is the only request the application makes. There is no
telemetry, no usage data and no machine identifier — the promise the tool makes
about the user's files has to hold for the network too, not only for the disk.

This is D25 for the direct and Microsoft Store builds; the Mac App Store build
is store-managed under D33. `docs/RELEASE.md` has the release process.

### 10.7 CLI and agent skill

The CLI binary is `wtc`, built from `crates/worktree-cli` as a thin adapter over
`worktree-core`; the desktop application binary keeps the name `worktree-cleaner`.
It covers the project surfaces: worktrees, build artifacts, and the read-only
disk-hygiene report carried in the snapshot. System caches, simulators, tool
data, containers, and virtual machines remain desktop-app surfaces.

- `wtc scan <path> [--json] [--output <file>]` runs the same read-only scan as the
  desktop app and writes the `ProjectSnapshot` contract (section 10.5) to stdout
  or a file. Its flags carry the scan knobs (depth, timeouts, activity days,
  untracked-as-unsafe, whitelist). Path failures have distinct exit codes: 3 for a
  missing path, 4 for a non-repository, 5 for permission denied; 2 is invalid
  usage or a safety refusal, and 1 is an operation failure.
- `wtc plan <snapshot.json> [--select <path>]... [--min-artifact-mb <n>]` builds a
  `CleanupPlan` with the same default selection as the desktop page (Safe items;
  artifacts at or above 10 MB, plus any Safe artifact with an unknown size).
  `--select` chooses exact paths; Review items are permitted there because the
  selection is the confirmation, Unsafe items are refused. Whitelist hits become
  blockers and leave both channels, and the D13 thresholds produce `ack_reasons`
  (a bundled artifact counts as a possible independent deletion because the
  executor deletes it on its own if its worktree is skipped or fails).
- `wtc clean --plan <file> --snapshot <file> [--acknowledge]` executes only the
  plan object through `worktree-core::cleanup`, so D5, D6, D11 and D14 hold
  unchanged. It refuses blockers, empty plans, and any plan needing D13
  acknowledgement until `--acknowledge` is passed.
- `wtc workspace <path>` discovers repositories read-only; `wtc skill` prints the
  agent skill; `wtc --help` lists the exit codes.

The agent skill is one source file, `skills/worktree-cleaner/SKILL.md`. The CLI
embeds it with `include_str!` for `wtc skill`, and the front end imports the same
file with Vite `?raw` for the copy button; a test asserts all three are the same
document.

The desktop application bundles the CLI as a Tauri sidecar (`bundle.externalBin`,
staged by `scripts/stage-cli.mjs`). **Settings → CLI and agent skill** offers
**Install CLI**: on macOS it writes a small launcher at `~/.local/bin/wtc` that
calls the bundled CLI (so app updates update it), and on Windows it copies
`wtc.exe` to `%LOCALAPPDATA%\Worktree Cleaner\bin\wtc.exe` (a Store package's
install path changes with every update, so a stable copy is used and refreshing
it is another click). It reports whether the folder is on the app's inherited
PATH, makes no network request, refuses to overwrite a foreign Unix launcher or
an unowned Windows copy, and is unavailable in the sandboxed Mac App Store build
(where the host command refuses it too). **Copy skill** copies `SKILL.md` to the clipboard.
The release workflow publishes `wtc-macos-universal` and
`wtc-windows-x86_64.exe` beside the app assets (the macOS copy is signed), so
agents can install the CLI without the app; README has the commands.

