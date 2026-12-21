# Development Contract

This file is the single source of constraints for development. `docs/PRODUCT_PLAN.md`
and the frozen UI prototype under `src/` are the design source of truth. Any
deviation must change this file or the product plan first, and only then the code.

---

## 0. Baseline

The following content was frozen by these commits and counts as "design agreed":

| Category | Files | Status |
|---|---|---|
| Product design | `docs/PRODUCT_PLAN.md` | Frozen |
| Development constraints | `docs/DEV_CONTRACT.md` (this file) | Frozen |
| Data contract | `src/types.ts` | Frozen (field-for-field with the Rust structs) |
| UI prototype | `src/App.vue`, `src/views/`, `src/components/`, `src/state.ts`, `src/format.ts`, `src/styles.css`, `src/mock/snapshot.ts` | Frozen (interaction and information structure) |
| Prototype build | `scripts/build-preview.mjs` | Frozen |
| Not yet covered | `crates/` (partially), `src-tauri/` | `worktree-core` is in progress; `src-tauri` is a running shell (window, icons, one command) |

Frozen means **the UI structure and the decision semantics are not to be changed
casually**. The freedom left at the implementation level is described in section 6.

**Baseline commits**: `a45c0ea` (product design and UI prototype), `408db1d`
(baseline record). Any later change to the files above must state its
justification in the commit message (change control is in section 6).

The five local commits made before the language convention was adopted were
rewritten so that every commit message is English. Their content is unchanged —
the tree hash is `f4928e0c1cb52b73eab087ada3232e0679feae4c` both before and after
the rewrite. The earlier hashes map as bdfc990 → a45c0ea, a8e2edc → 408db1d,
3fe4d9f → db2a517, a215f63 → 5f6f87c, 29a982c → 6f39c30.

**Form-factor change record (2026-10-11)**: the delivery form was extended from
"a Tauri desktop application" to "Form A read-only report → Form B local daemon +
browser → Form C Tauri desktop shell", per section 10 of the product plan. The
same change added D17–D22, reworked the P2–P6 stages (section 5) and settled the
dependency-fix question that section 7 previously listed as open.

**Language rule (2026-10-11)**: the project is an international open-source
project, so everything that ships as open source is English. See D23. Content that
is deliberately kept out of the open-source distribution may be written in
Chinese; the local notes under `.workbuddy/` are gitignored and are the only such
case today.

**Language rule extension (2026-10-13)**: UI chrome may additionally ship as
locale tables under `src/i18n/`. `en.ts` remains the source locale and the
default; every further locale is a translated table whose keys must match `en.ts`
exactly (asserted by a test). Scanner-produced reason `text` and `evidence` are
data, not UI chrome, and stay English. See D23 and section 3.

**Positioning change record (2026-11-29)**: the product is a safety audit for the
generated data that development tools and coding agents leave on a developer's
machine. Git worktrees remain the original and deepest surface, and the name and
promotion stay **Worktree Cleaner**. Other surfaces are separate opt-in modules
with their own evidence, plan, re-check, and executor; D34 defines the boundary.
No new surface ships until its product-plan row and its tests exist.

---

## 1. Immutable design decisions

Numbered D1–D34. Each one is a hard constraint; violating it is an implementation
bug. D17–D34 are form-factor, surface, and repository-wide constraints.

| ID | Decision | Why | How to verify |
|---|---|---|---|
| D1 | Scanning is read-only: it does not write to the repository or to target directories. The only write is the local operation log | Users must be able to scan first and decide later | `git status` is unchanged after a scan; target directory mtimes are unchanged |
| D2 | The level of a record is decided by the **most severe** entry in `reasons`. No independent scoring | Every level must trace back to concrete evidence | Unit test: the presence of any Unsafe reason forces the whole record to Unsafe |
| D3 | Failures downgrade: a timeout, a permission error, or a non-zero command exit produces `Review`, **never `Safe`** | Without evidence you cannot call something safe | Inject a timeout and assert the level is Review and carries `cannot_verify` |
| D4 | The main worktree is never a deletable **worktree item**, even when clean. It can leave only through the separate D32 whole-clone removal action, which moves the whole clone to the system Trash; it is never passed to `git worktree remove` or a raw directory delete | Deleting the main worktree as an ordinary cleanup item deletes the repository without a clone-level confirmation; moving the whole clone to Trash keeps the operation recoverable | Assert the main worktree carries `wt.main` and is Unsafe; a `CleanupPlan` never contains it; the clone action is the only path that removes the clone root |
| D5 | Artifact directories — and the separate system-cache directories governed by D27 — are removed only through the system Trash. **No permanent delete of artifact directories, no bypass switch.** Worktree directories are governed by D6 and are permanently removed through Git's worktree API (gix) | Artifact directories inside a user's workspace must be recoverable; worktrees must keep Git metadata consistent, and removing their working directory with Git is permanent | On macOS, a deleted artifact directory can be found in the Trash and put back; the plan and result state that worktree removal is permanent and does not use the Trash |
| D6 | Worktrees are removed only through Git's worktree API: gix's recursive `remove_worktree` performs the removal, and the metadata is pruned afterwards. Raw `rm -rf` / `remove_dir_all` on a worktree directory is forbidden. This removal is permanent: the working directory and any untracked files are deleted, and the branch ref remains | Git metadata must stay consistent, and the reader must not mistake worktree removal for a recoverable Trash move | `git worktree list` shows no leftovers after removal; no raw-delete call exists in the code paths; the confirmation and result copy name the permanence |
| D7 | An artifact directory name is only a candidate hint. The verdict must rest on: whether Git tracks it, whether it holds authored content, its activity, and whether it is a symlink escaping the project | "It is called build, so delete it" destroys source code | Counter-example test: a `build/` directory containing tracked files must be Unsafe |
| D8 | An artifact directory must never be treated as a project root and walked into | Treating `node_modules` as a project root deletes package-internal `dist/`, leaving a tree that looks installed but is corrupt and needs a network restore | Counter-example test: a `node_modules` containing `package.json` must not be recognised as a project root |
| D9 | Every decision carries four elements: `code` + `severity` + `text` + `evidence` | "A verifiable reason" is the core promise of this product | Struct fields are not optional; every reason in the UI can be expanded to show its evidence |
| D10 | Before deletion, the path must pass the eight checks **in order**, and verification may only tighten — a resolved path never grants permission the literal path lacked. Protection is decided on a case-folded comparison key, so a protected location is refused in **any** spelling of it (macOS ignores case, and `realpath` does not correct it), and on Windows a component Win32 would read as a different name is refused outright | Guards against symlink escape, spelling tricks, and empty-variable collapse | The whole fuzz corpus is rejected — including the case variants and both canonical spellings of every symlinked protected location; the ancestor-symlink case is rejected; and the precedence of the checks is pinned by a test that applies two rules at once and asserts which one is reported |
| D11 | Between plan generation and execution, the target identity (path + size + mtime) and its activity are re-checked | Guards against "safe when planned, changed when executed" | Modify the target after planning and assert the item is skipped |
| D12 | Default selection: `Safe` is selected, `Review` is not, `Unsafe` checkboxes are disabled. `Review` rows are grouped by what removal can lose: the clean/no-untracked group and the untracked group offer one explicit group action after their impact is shown, while recent activity, detached HEAD, an index lock, and incomplete checks stay one-by-one. A `Review` item runs only when the reader selects it explicitly, and only while the re-check still returns `Review` with unchanged decision fields; `Unsafe` never runs. Group actions are never automatic. A cleanup clears the selection; remaining `Safe` items can be added back with one explicit action without clearing a `Review` choice | Defaults must be conservative, and "needs confirmation" must remain actionable instead of turning every explicitly confirmed item into a silent skip. Grouping shortens the decision without hiding the loss: branches are kept, untracked files are named on the plan, and an unknown Review reason is never batched | The UI tests cover the default, both group actions, the individual attention path, the refusal of `Unsafe`, and Safe re-selection after a cleared run; the execution layer still tests the explicit Review path. A `reviewLane` unit test sends an unknown reason to attention |
| D13 | High-risk confirmation: 5 or more items, or any `--force`, or more than 10 GB estimated reclaimable in one run requires an explicit manual acknowledgement | Large actions need a human pause | The plan object exposes `ack_reasons`; the execute button stays disabled until acknowledged |
| D14 | Execution is serial. A failure on one item does not affect the others. No concurrent deletion | Failures must stay attributable; no confusing partial success | Single-failure test: the remaining items still complete |
| D15 | The log is written locally only, never sent anywhere, and records time / action / target / reason / result / size | After-the-fact traceability is the basis for trust | Assert on log contents; no network call exists anywhere in the code |
| D16 | macOS and Windows are verified **separately** on real machines | Trash and Recycle Bin are two different mechanisms; verifying one does not verify the other | One verification record per platform |
| D17 | A read-only form (the Form A web page, and any display-only artifact) must not contain any deletion or write capability — not even an entry point that asks a backend to delete | The responsibility of each form must be unambiguous: read-only means read-only | A code-scan assertion over the build output: no deletion-related call is present |
| D18 | Deletion and writing may only be performed by a local process, and only when driven by a plan object. No form may let a web page trigger a filesystem write directly | Execution authority must live locally and stay reviewable | Form A has no write path; Form B's `execute` accepts only a plan object |
| D19 | Form B's daemon must: bind to `127.0.0.1` only; generate a random token on every start; strictly validate `Origin` and `Host` against DNS rebinding; never use a wildcard CORS policy; and require in-UI confirmation in addition to the token for destructive endpoints | A local port is reachable from the browser, so a malicious page can send requests | `lsof` shows no externally reachable listener; requests without a token and cross-origin requests are rejected; execution without confirmation is refused |
| D20 | `snapshot.json` must carry `schema_version` and is the only contract between the CLI and the web page. On a higher version the page must say the viewer needs an upgrade; it must never guess at fields | Once published, an interface cannot assume both ends upgrade together | Round-trip test on the contract; feed a higher version and assert a clear error |
| D21 | No form may weaken the existing constraints: D5 (artifact directories through the Trash only) and D6 (Git's worktree API only) hold in every form | Changing the form is not a reason to relax safety | One verification record per form, each covering D5 and D6 |
| D22 | The report web page must open with no network and no server (assets inlined) and must not introduce a runtime backend dependency | The availability of a read-only form should not depend on the environment | Open it offline over `file://` and complete a full review |
| D23 | **English for everything that ships as open source.** Code, comments, identifiers, documentation, commit messages, file names, and user-visible strings in the repository are English, and English is the default and the source locale. The one exception is UI locale data under `src/i18n/`: the English source table plus one translated table per additional locale, keys identical to the source table, file names and keys in English. Content deliberately kept out of the open-source distribution may be written in Chinese | This is an international open-source project; a mixed-language repository is not reviewable by the community it targets | A scan of tracked files finds no non-English natural language outside `src/i18n/`; every commit message reads in English; a test fails when any locale table's keys differ from `en.ts` |
| D24 | **The disk-hygiene audit is advisory and never an input to a deletion decision.** It is read-only (D1), it reports `Unknown` — never "met" — for every rule it cannot observe from inside one repository, and no part of the cleanup path may read it. A rule's level is the worst finding it has; `Ok` means a check ran and found nothing. The rule set is the one in `docs/DISK_HYGIENE.md`, and its ids, its situations and its copy are pinned to that document by test | A cleanup verdict and a policy report answer different questions. Letting one move the other would either block a removal for a reason the user cannot act on in that step, or read a policy breach as permission to delete. And a rule reported as met when nothing was checked is D3's failure mode wearing a different hat | `cleanup.rs` builds a plan from worktree and artifact records only; a plan built alongside a report full of violations is unchanged. A test asserts the audit's rule ids equal the policy document's table, and that only the rules the document itself marks unobservable are reported `Unknown` |
| D25 | **The direct desktop build updates itself, and that check is the only request it makes.** The feed is the project's own release page; every artifact is signed with the updater's private key, and the public key ships inside the app, so an artifact that does not verify is refused rather than installed. The check runs once per launch, silently: a failure leaves the app working and says nothing until the Settings page is opened. Nothing is uploaded — no telemetry, no usage data, no machine identification — and the browser preview never checks, because it cannot install anything. The Mac App Store and Microsoft Store MSIX builds are the D33 exceptions: their stores own installation and updates, so those builds make no request | An app that deletes directories has to be updatable without the reader going to fetch a download by hand, and it has to be able to say that what it downloads is the build this project published. A check that phones home is a different promise than the one this tool makes about the user's files | The app starts with an update on the feed and offers it, naming the version; the same feed with a corrupted signature is refused; the app makes no other request, which the interface says on the update row; a Mac App Store or Microsoft Store MSIX build makes no request and shows no check control |
| D26 | **The initial scan and the execution re-check apply the same rules, and their verdicts must agree on at least 90% of records.** A larger difference is a defect in the initial scan: the scanner is corrected, not the user blocked or asked to resolve it. `Review` → `Review` is agreement; only a changed verdict counts. The comparison is over the records both passes judge, not over a hand-picked plan | The first answer has to be trustworthy. A re-check that keeps overturning the scan means the scan was not answering the same question, and a runtime gate would only hide that defect while making the user pay for it | A recorded comparison over a real project re-checks every record and reports the mismatch; the SwiftPM manifest regression that produced `af.cannot_verify` on every `.build/out` is covered by scanner tests, and the real-project measurement is 0 mismatches in 261 records (173 artifacts + 88 worktrees) |
| D27 | **System caches are a separate opt-in surface.** Only the known cache roots in product plan §5.1 are inventoried; a known owner is `Safe`, an unrecognised owner is `af.unknown_cache` at `Review`, a credential-looking file is `af.credentials` at `Review`, and a nested repository, escaping symlink or whitelist hit is `Unsafe`. Cache records never enter `ProjectSnapshot` or the project plan. A selected cache moves only through the system Trash after the cache executor re-checks its path, size and verdict. Docker data, CI runner state, Application Support, Downloads and arbitrary `~/Library` content are not cache records. | A cache has no Git history and cannot borrow the worktree/artifact verdict; mixing it into a project plan would make one page's decision act on another surface. The known-root boundary is the only verifiable owner evidence available without guessing. A cache is downloaded third-party content, so a credential match there is evidence to confirm rather than a personal secret to prohibit. | `cleanup.rs` never reads `CacheSnapshot`; a cache plan has no worktree channel. A known cache is `Safe`, an unknown one `Review`, and a credential inside a cache is `Review` in tests. |
| D28 | **Workspace discovery is a read-only launcher, not a batch cleanup.** A selected folder that is not a repository may be searched for Git repository roots. Discovery skips hidden and generated directories, never follows symlinks, and does not scan or delete. Selecting a repository starts the ordinary one-repository scan, with its own default-branch decisions; a separate scan-all action may scan each listed repository into its own snapshot. | The existing model anchors every worktree verdict to one repository. Discovering repositories removes the "not a Git repository" dead end without inventing a second, cross-repository decision model. | A workspace fixture reports nested repositories once, folds linked worktrees into their main repository, and ignores generated trees including `.worktrees`, `node_modules`, dependency checkouts and `CACHEDIR.TAG` build roots; the workspace payload is separate from `ProjectSnapshot`; a repository row leads to one repository's scan or cached snapshot, never a workspace-wide plan. |
| D29 | **Build caches are a separate opt-in surface, limited to tagged roots.** The ordinary scan of a folder also discovers tagged build roots under it, so no second scan action is needed; a folder picker is offered only when no scan history exists, and discovery is read-only with only a directory carrying `CACHEDIR.TAG` becoming a record. Selected build caches may appear as a separate channel on the project confirmation page, but the executors and re-checks remain separate. A tagged root is a known rebuildable cache, while credentials, recent activity, symlinks and whitelist hits follow the system-cache rules; the credential walk skips reproducible dependency checkouts inside the root, but not the root's own files. Selected roots move only through the system Trash after a re-check. The surface never reads a project snapshot or a known system-cache root. | A SwiftPM build root contains dependency checkouts and outputs that are disposable, but it is outside every repository and outside the known cache table. A tag is the only verifiable evidence available without guessing at a folder name; leaving the surface out would force the reader to delete generated build trees with a raw filesystem command. | A fixture with a tagged root and an untagged directory reports only the tagged root; the generated plan has no worktree channel; a move goes through the Trash and a size or safety change is skipped. |
| D30 | **A clean worktree can be Safe without a merged branch when the branch ref survives and every ignored entry is proven disposable.** The rule is `wt.reclaimable_clean`: not main, locked, detached, prunable, dirty, or untracked; a local branch exists; every ignored top-level entry is either a Safe artifact record, a verified reproducible nested checkout with a `.git` directory, Finder's `.DS_Store` metadata file, a zero-byte file, or a directory containing only those; a `.git` file (linked worktree or submodule), another worktree, and the `.worktrees` / `.worktree` layout are never disposable. It replaces `wt.unmerged`, `wt.no_upstream`, `wt.unpushed_branch` and `wt.recent_activity`; it never replaces a credential, active lock, incomplete check, or any Unsafe reason. A stash is not a condition because it lives in the common Git directory and survives removal. The executor re-runs the rule with a fresh artifact scan before deleting. | Worktree removal keeps the branch ref; a clean checkout does not lose commits. The only remaining loss is ignored content, and a directory name cannot prove it is disposable (D7). This rule expands the Safe set only when the loss is independently proven, including another worktree that would otherwise be deleted with its parent. | Unit fixtures cover no ignored entries, a Safe artifact, a recent/unsafe artifact, a verified nested checkout, a `.git` file (linked worktree/submodule), a Finder `.DS_Store` metadata file, a `.DS_Store` mixed with an unknown file, an empty unknown tree, a non-empty unknown tree, an unreadable ignored list, a protected nested worktree and a stash. A real scan test creates an unmerged branch with an ignored `node_modules` and an empty `.private-dependencies/prepare.lock` and expects `wt.reclaimable_clean`. An execution test removes that worktree, keeps the branch ref, and skips it when a fresh artifact scan no longer proves the rule. |
| D31 | **Same-remote clone discovery is automatic but bounded and read-only.** When the selected path is itself a repository, discovery also searches its parent folder for repository roots, reads only each candidate's `origin` URL (never a network request), and reports independent clones whose normalized origin matches the selected repository's origin. The match folds `https`, `ssh` and `git@` spellings and ignores every other remote name. Hidden, generated and `CACHEDIR.TAG` directories and symlinks are skipped; linked worktrees and submodules are not independent clones. The parent search stops at the existing depth/entry limits and is skipped when the selected repository is a linked worktree, has no `origin`, or its parent is the home or filesystem root. The repository page may scan every discovered repository in one action, but each result is a separate snapshot; each repository is still cleaned on its own, and discovery never merges cleanup plans or runs a cross-repository deletion. | A clone is not a worktree: its commits and refs live in a separate object store, so `git worktree list` cannot find it. Searching the whole disk would be slow and surprising. The parent folder is the predictable scope for the common `developer-root/repository` layout, and `origin` is the clone identity; matching every remote would report unrelated projects such as `sayall-macro-platform`. A batch scan removes the repeated wait without weakening the per-repository default-branch verdict or the one-plan-per-repository rule. | A sibling clone with the same origin over another transport is returned; a different origin is not; a repository without `origin` is not expanded; a linked worktree is not returned; a secondary remote is not a match; the parent scope is bounded by the existing discovery limits; a workspace-wide scan returns one snapshot per repository and continues after one repository fails. |
| D32 | **Removing a whole clone is a separate clone-level action, not a worktree deletion.** A clone is eligible only when its worktree scan is complete, its main worktree is clean and on a branch, its main branch has an upstream and is not ahead, it has no stash, no other Review/Unsafe main-worktree reason, and every linked worktree is Safe. The action runs the path guard and whitelist on the clone root before it touches anything, removes every linked worktree through Git's worktree API, re-checks that only the main worktree remains, re-checks the main worktree and the clone path, and moves the **whole clone including `.git`** to the system Trash. If any linked removal is skipped or fails, the main clone is not moved. Whole-clone removal never enters a `CleanupPlan`, never batches two clones, and never permanently deletes an artifact or clone directory. | A clone is the unit the user asked to remove, but a main worktree is the repository itself. A separate action gives it its own confirmation while preserving the ordinary D4 worktree protection and D6 worktree API for linked worktrees. Moving the clone to the Trash keeps the repository recoverable without a raw delete; a failure in a linked removal leaves the main clone untouched, and a protected clone root is refused before its linked worktrees can be lost. | An incomplete scan, dirty main worktree, missing upstream, stash, non-Safe linked worktree, or non-main worktree reason leaves `eligible = false`; a successful action has one `clone-retire` result and the whole clone is in the Trash; a linked removal failure leaves the main path on disk; a whitelisted clone root leaves its linked worktrees untouched; the path guard and whitelist are re-run; no `clone-retire` item can appear in `CleanupPlan`; a source scan of cleanup.rs finds no raw directory delete. |
| D33 | **One source and three distribution channels.** `main` is the only source; a tag names the commit every channel builds from. The direct GitHub, Mac App Store and Microsoft Store MSIX builds differ only by public build configuration and a build-time channel value. The direct build checks the project's GitHub feed; the Mac App Store and Microsoft Store MSIX builds make no update request and are updated by their store. No private key, provisioning profile or store API credential is committed. | One source prevents channel drift; a store that owns installation also owns updates; keys are operational credentials, not source. | A build carries exactly one channel; the direct build checks the feed; the Mac App Store and Microsoft Store MSIX builds make no request and hide the check; secrets exist only in protected environments; `src/update.test.ts` covers all channels. |
| D34 | **The product covers generated data from development tools and coding agents, and it stays Worktree Cleaner.** Git worktrees remain the original and deepest surface. Every additional surface is opt-in and separate: its own record type, evidence rule, and tests, plus its own plan, re-check, executor, and result copy when it has a deletion path. A read-only surface may ship first, but it has no execute command and may not borrow another surface's executor. A read-only inventory may identify an item by a standard format or a tool-provided report without proving it disposable; the page must say that identification is not deletion evidence. A surface never enters `ProjectSnapshot`, another surface's plan, or a cross-surface automatic selection. A surface is admissible only when ownership and regenerability are proven by a standard marker, an official tool cache location, a native tool API, or explicit user configuration; the core must not depend on any single agent's or tool's private directory layout. Session histories, transcripts, memories, credentials, user documents, and evidence stores are never cache records. Resources that cannot safely move through the system Trash may use a native tool API only when the surface is documented in the product plan; permanent actions must be named before execution. Unknown or unreadable data stays `Unknown` or `Review` and is never selected automatically. | Vibe coding leaves the same loss question across worktrees, artifacts, tool caches, simulator images, and agent data. One evidence-first model keeps the product trustworthy as it grows; a generic cleaner or a per-vendor directory guess would turn each new surface into a new unsafe deletion path. Keeping the name preserves the origin and the hardest case: a worktree holds uncommitted work and Git metadata. | Each shipped surface has a product-plan row and a fixture; a surface's plan cannot contain another surface's records; an unknown agent path has no deletion entry point; a test creates a tool-style directory with a session file and asserts it is not a cache record unless the surface's evidence is present; a native-deletion surface test asserts the permanent warning and explicit confirmation; a read-only surface has no registered execute command; no core scan reads a vendor-specific layout as a precondition. |

---

## 2. Architecture constraints

All three forms share one core; only the outermost layer differs. Dependencies are
single-direction and must never be reversed:

```
Form A: static web page ────── reads snapshot.json (read-only, no execution)
Form B: browser ── HTTP(127.0.0.1 + token) ──┐
Form C: Tauri desktop shell ── IPC ──────────┤
                                            ↓
       worktree-core (pure Rust: Git parsing, state evaluation, artifact scan, path verification)
                                            ↓
                                     local filesystem / system Trash
```

- `worktree-core` does not depend on Tauri, and it does not depend on any single
  agent vendor's directory layout as a precondition. Recognising an agent only
  labels a path; failing to recognise one is not an error and must not be guessed.
- A cleanup surface is a module with its own record type, evidence rule, plan,
  re-check, and executor. It never reads another surface's records, and shared
  helpers carry only generic facts such as path validation, size measurement, and
  evidence formatting. A new surface may not reuse worktree or artifact verdicts.
- Form B's daemon and Form C's Tauri host only forward calls and adapt to the
  platform. They must contain no decision logic and only hand a plan object to the
  execution module.
- `worktree-core` performs **read-only scanning only**. Execution lives in a
  separate module and is driven exclusively by a plan object; scanning must never
  delete anything as a side effect. `workspace.rs` discovers repository roots and
  `cache.rs` inventories system caches; neither is part of the project snapshot.
  The cache executor is separate from `cleanup.rs` and has no worktree channel.
- All Git calls are collected in a `git` submodule of `worktree-core`, and the
  internal `.git` file format is never parsed (use command output such as
  `git worktree list --porcelain`).
- The front end never re-implements decision logic: the UI only displays, filters,
  and selects. Levels and reasons always come from Rust output.
- Contract direction: Rust `serde` output is the front-end contract. Fields are
  `snake_case`, and unit enum variants serialise to `"Safe" | "Review" | "Unsafe"`.

---

## 3. Naming and contract rules

- Reason codes use the `wt.*` / `af.*` form (worktree / artifact). `af.unknown_cache`
  is the one additional code used by the separate cache inventory; it does not
  change any `af.*` meaning. They are **additive only**: a semantic change requires a new code, and retired codes are
  marked deprecated but never reused.
- Hygiene findings use a **separate** identifier family — `L1`–`L7`, `T1`–`T5`,
  `B1`, `B1.1`, `B2`–`B5`, `Q1`–`Q3`, `X1` — and the two families must not be
  mixed: a reason code answers "may I delete this", a hygiene rule answers "is the
  repository shaped the way the policy requires". Both are additive on the same
  terms. The rule list, the situations a rule can be in, and the one-line fix for
  each come from `docs/DISK_HYGIENE.md`: the Rust side compiles that document into
  its tests and asserts the table there equals `HygieneRule::ALL`, and
  `src/architecture.test.ts` pins the TypeScript union, both locale tables and the
  set of `(rule, situation)` pairs to the same source.
- A message-table key may not contain a dot, because the locale test walks a table
  by splitting a leaf path on dots. `B1.1` therefore lives in the tables as `B11`,
  and `hygieneRuleKey` in `src/format.ts` is the only place the two spellings are
  mapped. The wire format keeps the dot: that is what the policy document calls the
  rule, and the front end must not invent a different name for it.
- `WorkspaceSnapshot` and `CacheSnapshot` have their own schema constants
  (`WORKSPACE_SCHEMA_VERSION`, `CACHE_SCHEMA_VERSION`) and are not read as
  `ProjectSnapshot`. A system-cache record reuses `ArtifactRecord` with
  `worktree_path: None` and null Git fields; it never appears in a project plan.
- `src/types.ts` matches the Rust structs field for field. A change on either side
  must be mirrored on the other side within the same commit, and
  `src/architecture.test.ts` now enforces it mechanically: it reads the field names
  out of both sources and fails when they disagree, for `ProjectSnapshot`,
  `WorktreeRecord`, `ArtifactRecord`, `CleanupPlan`, `ResultEntry`, `HistoryEntry`,
  `ScanOptions`, `ExecutionOutcome`, `Reason`, `SafetyAssessment`,
  `HygieneFinding`, `HygieneRuleStatus` and `HygieneReport`, and compares the
  `wt.*` / `af.*` code lists the same way. The Rust side additionally asserts a
  serialise/deserialise round trip on a sample.
- **Adding a field to `ProjectSnapshot` bumps `SNAPSHOT_SCHEMA_VERSION`** (D20).
  It is 3 since `hygiene` was added, and the constant is defined twice on purpose —
  the Rust core owns the format, the front end reads it — with a test that fails
  when the two numbers drift.
- Optional numbers use `Option<u64>` (front end: `number | null`):
  **"cannot be measured" must be distinguishable from "0"**, and the UI shows
  `unknown` and `0 B` respectively.
- Every reason must carry a non-empty `text` and a non-empty `evidence`. The
  constructors assert this in test builds.
- Internal naming is free, but field names that appear externally, reason codes,
  and operation text (such as `git worktree remove --force -- "<path>"`, the
  equivalent Git operation) are part of
  the contract and must not change casually. A path reaches Git after a `--`
  separator, and the command shown in the plan is the one the executor builds: the
  executor re-derives it from its own re-check rather than parsing that string.
- Language: identifiers, comments, documentation, commit messages, file names, and
  user-visible strings are all English (D23). The only exception is UI locale data
  under `src/i18n/`: table keys and file names stay English, the English table is
  the source, and a new locale is a translated copy of it. Commit messages are
  written as `type(scope): short imperative summary`, followed by a body explaining
  what changed and why.
- User-visible strings live in `src/i18n/en.ts` and are read through
  `src/i18n/index.ts`, which is the single swap point for adding a locale. Domain
  text produced by the scanner (a reason's `text` and `evidence`) is data rather
  than UI chrome and stays with the record.
- **"Released space" counts only items whose result is `Ok`.** An artifact that left
  together with its worktree was not a separate move, a skipped or failed item freed
  nothing, and an item whose size was never measurable contributes to
  `freed_unknown` rather than to `freed` — a figure that cannot be stood behind is
  worse than a smaller figure. Every total on screen is an estimate and is presented
  as one; the figure is logical file bytes, not physical allocation. APFS clone
  copies, hard links, compression, and deduplication can make the actual release
  smaller. The volume's free space is not read before and after, so no figure claims
  to be exact.
- The locale registry is reactive: `index.ts` exports a reactive `messages`
  object plus `applyLocale(choice)`, which resolves `system` through
  `navigator.languages`, replaces the top-level keys, and updates
  `document.documentElement.lang`. The Settings choice (`system` / `en` /
  `zh-CN`) is persisted and re-detected on the `languagechange` event while
  `system` is selected. Anything that captured copy at load time (nav labels,
  status labels, demo data) must be rebuilt or read at render time instead.
- File names are English, lowercase, and use `kebab-case` for docs and scripts.
  Rust and TypeScript files follow their ecosystem conventions (`snake_case` for
  Rust modules, `PascalCase.vue` for components).

---

## 4. Testing requirements

- **Every reason code that is still emitted has at least one positive and one negative
  case.** The list of codes is in the decision tables in section 5 of the product plan.
  A code retained only so that audit logs written by an earlier version still render is
  exempt from the positive case, but must carry a test proving it is no longer produced.
  Today that is `wt.stash` (see the note under product plan §5.1).
- The path validator must have a fuzz test (cargo-fuzz or proptest). Invariant:
  **any path that passes verification must be absolute, free of NUL bytes, and free
  of `..` path components.**
- The following counter-examples are mandatory; none may be skipped:
  - a `.build` directory with a `Package.swift` is rebuildable, while one without a manifest is `Review`;
  - a workspace discovery fixture finds nested repositories once and skips `.worktrees`, `node_modules`, symlinks and generated directories;
  - a known cache is `Safe`, an unknown cache owner is `Review` with `af.unknown_cache`, and a credential inside a cache is `Review` with `af.credentials`;
  - a `build/` directory containing Git-tracked files;
  - `node_modules` mistaken for a project root;
  - a path that collapses into its parent because a variable was empty;
  - an **ancestor** of the path being a symlink that points somewhere dangerous;
  - artifact size measurement timing out, which must display `unknown` rather than 0
    and must **leave the verdict where it was** — the verdict never depended on the
    size (see decision 5 in section 7);
  - the target being replaced, or becoming active, after the plan was generated.
- A protected location must be refused in **every spelling that reaches it**: any
  case (`/SYSTEM/Library/CoreServices`), and both the symlink spelling and the
  canonical spelling of a location whose parent is a symlink (`/var/db` and
  `/private/var/db`). The order of the eight checks is pinned as well — a case that
  applies two rules at once asserts which rejection is reported, because the order
  decides what the user is told.
- Front end: any UI change must leave `vue-tsc --noEmit` at zero errors and the
  build passing.
- Front end layout is checked in a **real browser**, not in a unit test, because
  where a line breaks and how wide a row is are layout results: `pnpm test:theme`
  drives the appearance modes and `pnpm test:layout` drives the page grid — every
  page's margins against the worktree page's, and on the list pages that no row
  spills, that no name wraps and no two rows overlap, in both locales, at the app's
  default window size. A stylesheet assertion cannot know how wide "Must not
  delete" is in the machine's font, and happy-dom does not lay out a row at all.
- Rust: `pnpm lint:rust` must pass. It runs `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets`, and what that fails on is declared in
  `[workspace.lints]` in the root `Cargo.toml`: `clippy::all`, `clippy::pedantic`,
  the rustc `unused` group and `unsafe_code` are **denied** — with the single
  documented libgit2 configuration exception in `git2_runner.rs`. `clippy::nursery` stays a
  warning on purpose — those lints are experimental and change between Clippy
  releases. The ten `pedantic` lints that remain allowed are each listed with their
  reason in `Cargo.toml` and in `AGENTS.md`; adding an exception without one is the
  thing to look for in review.
- Rust tests: `cargo test -p worktree-core` must pass, and CI runs it on macOS and
  Windows on every pull request. Until 2026-11-20 the workflow ran the lints and
  never the tests, so P0's first acceptance criterion — "`cargo test -p
  worktree-core` is green" — was checked on whoever's machine happened to run it, or
  not at all. What that cost is in §7: a fixture helper opened directories with
  `File::open`, which Windows refuses, so sixty tests were red there and nobody
  could see it.
- Platform: macOS verifies the Trash path on a real machine before every release;
  Windows verifies the Recycle Bin path separately. Both results are recorded
  separately.

---

## 5. Deliverables and acceptance criteria

"Done" for each stage means the checks below pass. They are executable checks, not
subjective judgement.

### P0 · Path validator and reason model

**Deliverables**: the path verification module in `worktree-core`, the `Reason` /
`SafetyAssessment` / `WorktreeRecord` structs, the worktree check implementation,
unit tests, and a fuzz target.

**Acceptance criteria**

1. `cargo test -p worktree-core` is green;
2. every `wt.*` reason code in the decision tables has a test case, and every reason
   carries non-empty `evidence`;
3. a fuzz corpus of at least 60 adversarial paths (covering `..`, ancestor symlinks,
   control characters, system roots, empty paths) is fully rejected;
4. a case that injects a timeout or a permission error asserts the level is `Review`
   and carries `cannot_verify`;
5. `cargo clippy -- -D warnings` passes.

**Status (2026-10-12): met.** 98 tests pass (89 unit, 5 path-corpus integration, 4
against a real repository); `cargo clippy --all-targets -- -D warnings` and
`cargo fmt --check` are clean. The worktree decision table lives in
`crates/worktree-core/src/worktree.rs`, its Git transport in `git.rs`, and the
real-repository checks in `tests/worktree_check_real_repo.rs`.

### P1 · Artifact scan and boundary detection

**Deliverables**: artifact type list, ecosystem attribution, size and file-count
measurement, Git tracking status, boundary detection.

**Acceptance criteria**

1. a `build/` directory containing tracked files is `Unsafe` with `af.git_tracked`,
   and its evidence names the number of matches;
2. `node_modules` is not recognised as a project root (the D8 counter-example passes);
3. a directory containing a nested `.git` or credential files is `Unsafe`;
4. an escaping symlink is `Unsafe` with `af.symlink_outside`, and its evidence names
   the target path;
5. a size-measurement timeout produces `Review`, and the UI shows `unknown`, not `0 B`;
6. every `af.*` reason code has a test case;
7. a build manifest at or above the artifact — for example `Apps/Web/package.json` above
   `Apps/Web/node_modules`, or `Package.swift` above `.build/out` — proves rebuildability;
   a manifest above the project root does not.

### P2 · CLI skeleton and the snapshot JSON contract

**Deliverables**: the `wtc scan --json <path>` subcommand, the
`schema_version` field, serialisation, and the CLI argument and exit-code conventions.

**Acceptance criteria**

1. output matches the contract in product plan section 10.5 — complete fields,
   correct types, `schema_version` present;
2. `git status` and target directory mtimes are unchanged by a scan (D1);
3. "not a Git directory", "directory does not exist", and "permission denied" each
   produce a distinct exit code and a clear message, and never a silent success;
4. output fields match `ProjectSnapshot` in `src/types.ts` field for field;
5. degraded scans (timeouts, permission errors) appear honestly in `warnings` and in
   the `reasons` of the affected records.

### P3 · Read-only report web page (Form A)

**Deliverables**: a single-file web page (inlined assets), an entry point for
dropping in a snapshot JSON, the three-level display and filtering, and export of the
cleanup plan as JSON.

**Acceptance criteria**

1. opened offline over `file://`, a full review can be completed (D22);
2. the three level counts, reason texts, and `evidence` shown by the page match the
   JSON item for item (compare 10 randomly chosen records);
3. the page contains no delete button, no deletion call, and no filesystem write path
   (D17, asserted by scanning the build output);
4. a `schema_version` higher than the page supports produces a clear upgrade message
   and no field guessing (D20);
5. the exported cleanup plan JSON matches the plan object and is accepted by the CLI
   directly;
6. `src/mock/` is no longer referenced by production code, `vue-tsc --noEmit` is at
   zero errors, and the build passes;
7. the disk-hygiene page reads the same snapshot, calls a rule met only where a check
   ran, and reports the rules no scan can observe as "not checked" with the audit's
   reason — never as met (D24).

### P4 · Local cleanup execution and logging (the execution side of Form A)

**Deliverables**: the `clean --plan <file>` command, the execution module, the
three-tier Trash fallback, the Git worktree removal (gix) / `prune` calls, and operation
log writing.

**Acceptance criteria**

1. macOS: after deletion an artifact directory can be found in the Trash and put back (D5); worktree removal is reported as permanent;
2. after the worktree removal, the worktree list shows no leftovers and `prune`
   runs as a follow-up (D6);
3. a worktree with untracked files **refuses to execute** until confirmed; after
   confirmation names the forced removal, and the untracked file
   list was already shown line by line in the plan;
4. a whitelist hit blocks the item and keeps it out of execution;
5. a target whose identity or activity changed after planning is skipped with a
   stated reason (D11);
6. a failure on one item does not affect the others (D14);
7. the log file contains time / action / target / reason / result / size, and no
   network call exists in the code (D15);
8. Windows: the Recycle Bin path is verified separately and recorded separately (D16).

### P5 · Local daemon and browser UI (Form B)

**Deliverables**: the local HTTP service (`scan` / `plan` / `execute`), token
authentication and `Origin` / `Host` validation, and the web page's HTTP data source.

**Acceptance criteria**

1. `lsof` shows a listener on `127.0.0.1` only, with no externally reachable listener
   (D19);
2. requests without a token, with a wrong token, and with a cross-origin `Origin` are
   all rejected;
3. `execute` accepts only a plan object and refuses to run before the second
   confirmation (D18, D13);
4. the full chain runs in a browser: scan → select → plan → execute → result → history;
5. `worktree-core` is unchanged in this stage (the reuse check);
6. the Form A read-only page and this form share one component set and differ only in
   their data source.

### P6 · Wrap-up

**Deliverables**: settings persistence, history read from the real log, plan export,
and the optional Tauri desktop shell (Form C).

**Acceptance criteria**

1. settings survive a restart;
2. history comes from the real operation log, including failed entries;
3. the exported file matches the plan object field for field;
4. if Form C is implemented: launching it calls the same core and the same execution
   module, and introduces no second decision implementation.

### Current coverage status

Last updated 2026-11-29. "Met" means a passing automated check exists and would
fail if the behaviour regressed. "Blocked" means the criterion belongs to a
deliverable that does not exist yet. Three rows are marked **renegotiated**: the
criterion as written cannot hold in the design that shipped, and the replacement
guarantee is named next to it.

| Stage | Criterion | Status |
|---|---|---|
| P0 | 1 · `cargo test` green | Met — 349 unit tests (347 passed, 2 ignored real-service checks) plus seven integration files (19 + 2 + 2 + 5 + 9 + 1 + 4) and the doc-tests |
| P0 | 2 · every `wt.*` reason code has a test case | Met — all 19 emitted codes in the decision table have a positive and a negative case, every reason asserts non-empty `text` and `evidence`, and `wt.stash` — retained for old audit logs, no longer emitted — has a test asserting it cannot reach a record |
| P0 | 3 · a corpus of 60+ adversarial paths is rejected | Met — 86 entries. The floor is set to the current count rather than left at 60, so the corpus cannot shrink unnoticed; a generated property test covers 20,000 random paths on top |
| P0 | 4 · an injected timeout or permission error yields `Review` with `cannot_verify` | Met — the injectable Git runner fails every call in turn (timeout, spawn error, non-zero exit, unknown default branch, unknown merge base) and each path yields `wt.cannot_verify` at `Review`, never a positive reason |
| P0 | 5 · `cargo clippy -- -D warnings` | Met, and widened into a real gate: `pnpm lint:rust` runs the format check and `cargo clippy --workspace --all-targets`, with `clippy::all`, `clippy::pedantic`, the rustc `unused` group and `unsafe_code` denied in `[workspace.lints]` (the one local `#[allow(unsafe_code)]` is the documented libgit2 config boundary). `clippy::nursery` stays a warning because those lints are experimental. The ten `pedantic` lints that remain allowed each carry their reason in `Cargo.toml` |
| P1 | 1 · a tracked `build/` is `Unsafe`, evidence naming the match count | Met — unit, plus a real repository where `dist/` is committed despite an ignore rule |
| P1 | 2 · `node_modules` is not recognised as a project root | Met — the walk never descends into a directory it has recognised as an artifact, and a real scan reports one record per worktree |
| P1 | 3 · a directory with a nested `.git` or credential files is `Unsafe` | Met — `.git` through `af.nested_git`, credentials through `af.credentials`. Credentials needed a code of their own: they are usually Git-*ignored*, which is precisely the case `af.authored_content` cannot see. The worktree root has its own bounded `wt.credentials` check, because worktree removal deletes ignored files too |
| P1 | 4 · an escaping symlink is `Unsafe` with the target in evidence | Met |
| P1 | 5 · a size-measurement timeout is reported honestly | **Renegotiated** — the criterion asked for `Review`; the verdict is now left alone and the size is recorded as `null` with a warning (decision 5) |
| P1 | 6 · every `af.*` reason code has a test case | Met — all 11 codes |
| P2 | CLI and snapshot contract criteria | Met — `crates/worktree-cli` builds `wtc`; `wtc scan --json <path>` emits the `ProjectSnapshot` contract with `schema_version` 4, and `crates/worktree-cli/tests/cli.rs` asserts the contract, D1 (the repository is unchanged after a scan), and distinct exit codes for a missing path (3), a non-repository (4), permission denial (5), invalid usage/safety refusal (2) and operation failure (1). The same reader rejects a newer `schema_version` with an upgrade message |
| P3 | 1 · offline over `file://`, a full review can be completed (D22) | Met for the sample data. Dropping in a snapshot file waits on the browser preview as before; the CLI now produces the snapshot |
| P3 | 2 · the page matches the JSON item for item | Blocked — the browser preview still reads the sample snapshot; the JSON contract is produced by `wtc scan` |
| P3 | 3 · no delete button, no deletion call, no write path (D17) | **Renegotiated** — the preview and the desktop shell share one component set, so deletion calls exist in the bundle and only the desktop can reach them. The guarantee is behavioural: in a preview every entry point refuses, asserted by `app.mount.test.ts` (decision 6) |
| P3 | 4 · a higher `schema_version` produces an upgrade message | Met for the CLI reader — `wtc plan`/`wtc clean` inspect `schema_version` before deserialising and name the supported version; the browser preview does not read dropped snapshots yet |
| P3 | 5 · the exported plan is accepted by the CLI directly | Met — `wtc clean --plan <file> --snapshot <file>` deserialises the `CleanupPlan` contract exported by the app; blockers, empty plans and D13 acknowledgement gates are enforced before `execute_plan` runs |
| P3 | 6 · `src/mock/` is not referenced by production code | **Renegotiated** — the preview is part of the shipped bundle, so `mock/` stays by design and its pages are labelled as sample data; `vue-tsc --noEmit` is at zero errors and the build passes (decision 7) |
| P3 | 7 · the hygiene page calls a rule met only where a check ran, and reports what it cannot see as not checked (D24) | Met — the audit's rule list, its situations and its copy are pinned to `docs/DISK_HYGIENE.md` by a Rust test that compiles the document in and a front-end test that walks both locale tables; the seven rules no scan can observe report `not checked` with the audit's own reason; `cleanup.rs` does not read the report, and a plan is unchanged by it |
| P4 | 1 · macOS: the artifact directory is found in the Trash afterwards (D5), and worktree removal is reported as permanent | Met — an integration test moves a real directory through the real Trash and takes it back out; the result copy names worktree removal as permanent |
| P4 | 2 · no leftovers after worktree removal, with `prune` as a follow-up (D6) | Met |
| P4 | 3 · untracked files force confirmation, then `--force` | Met — `--force` is re-derived from the re-check and never parsed out of the plan, and the plan page shows the file list line by line before it lets the run start; `wtc plan` lists the same files and `wtc clean` refuses an unacknowledged `--force` plan until `--acknowledge` |
| P4 | 4 · a whitelist hit blocks the item | Met |
| P4 | 5 · a target whose identity or activity changed is skipped with a stated reason (D11) | Met |
| P4 | 6 · a failure on one item does not affect the others (D14) | Met |
| P4 | 7 · the log has time / action / target / reason / result / size, with no network call (D15) | Met |
| P4 | 8 · Windows: the Recycle Bin path verified separately (D16) | Partially met — the Windows CI moves a real fixture through the system Recycle Bin; finding and restoring the installed app's directory is still the manual check in open item 1 |
| P5 | daemon and browser-UI criteria | Blocked — P5 not started |
| P6 | wrap-up criteria | Partly met — settings persist on the device, the history page reads the real log, the language picker ships, and the prototype wording is gone. Plan export copies JSON to the clipboard rather than writing a file. Appearance has `pnpm test:theme` and the page grid `pnpm test:layout`, both in a real browser (decision 5) |
| P6 | 5 · the direct build updates itself (D25); the Mac App Store and Microsoft Store MSIX builds are store-managed (D33) | Partly met — the updater is wired to the release feed with signature verification, the check runs once per launch and is silent on failure, and the state machine covers direct, Microsoft Store MSIX and MAS builds in `src/update.test.ts`; the browser preview refuses to pretend it can. The end-to-end half — an install from a real published release, and a feed whose signature does not verify — waits for the first release and is on the checklist in `docs/RELEASE.md` |
| P7 | 1 · SwiftPM `.build` is a recognised artifact with `Package.swift` evidence | Met — `ARTIFACT_KINDS` includes `.build`; the rebuild-marker test and the lookup contract cover it, and a missing manifest leaves it `Review` rather than `Safe` |
| P7 | 2 · a non-repository root discovers repositories without scanning or deleting | Met — `discover_workspace` has nested/generated-tree/symlink fixtures; the workspace page is a launcher, a batch scan produces one snapshot per repository, and the cleanup project remains one repository at a time (D28, D31) |
| P7 | 3 · system caches are a separate Trash-only surface | Met — known cache roots are inventoried, unknown owners are `af.unknown_cache` at `Review`, credentials are `af.credentials` at `Review`, and the cache executor re-checks before moving through the system Trash (D27) |
| P7 | 4 · tool data, Docker containers, and VM items have separate cleanup paths | Met — tool data moves only a Safe child with a valid `CACHEDIR.TAG` to the Trash; Docker removes only explicitly selected stopped containers with `docker rm`; VM items move only after explicit selection and a shutdown acknowledgement; each has its own plan, re-check, executor, and fixture, and `src/architecture.test.ts` checks the Tauri commands (D34) |

The rule for every row: a criterion counts as met only when a test in the
repository fails if the behaviour regresses.

---

## 6. Change control

**Free to change**: internal implementation, algorithms and performance, internal
naming, log wording, style details, and how unit tests are organised.

**Documentation change required first** (with the justification stated in the commit
message):

- any of D1–D34 in section 1;
- any field addition, removal, or type change in `src/types.ts` or the Rust structs
  (including `schema_version`);
- reason-code semantics (adding a code belongs here, and requires updating the
  decision tables in section 5 of the product plan in the same commit);
- the page inventory and information structure;
- the division of responsibility between the three forms (which form may execute).

**Forbidden**:

- providing any artifact deletion path that bypasses the Trash;
- moving decision logic into the front end;
- turning `cannot_verify` / `uncertain` into `Safe`, and equally into `Ok` in the
  hygiene report;
- letting a hygiene finding move a cleanup verdict, or letting the cleanup path
  read the hygiene report (D24);
- removing the `evidence` field from a reason;
- letting the scanning stage write anything other than the log;
- committing non-English content outside the locale tables under `src/i18n/` (D23).

---

## 7. Decided and open items

**Decided (2026-10-11)**

1. **Dependency fix (done)**: `@vitejs/plugin-vue` moved from `^6.1.0` to `^6.0.10`
   (the original version does not exist in the registry, which was the direct cause
   of the install failure), and `@types/node` was added (`tsconfig.json` includes
   `vite.config.ts` but the type package was missing). All dependencies now resolve,
   `vue-tsc --noEmit` is at zero errors, `vite build` passes, and the single-file
   prototype passes its interaction check.
2. **Delivery form**: "Form A read-only report → Form B local daemon + browser →
   Form C Tauri desktop shell (optional)". **A hosted SaaS form is not built.**
3. **`.workbuddy/`**: gitignored and never committed.
4. **Single-file prototype**: not committed (`dist/` is gitignored); it is
   reproducible through `scripts/build-preview.mjs`.
5. **UI strings (done)**: all user-visible strings were extracted into
   `src/i18n/en.ts`, read through the single swap point in `src/i18n/index.ts`.
   No locale switch ships yet; adding one means changing only that binding.
6. **Commit history (done)**: the five local commits made before D23 were rewritten
   in English with their content unchanged. Every commit from now on is English.

**Decided (2026-10-12)**

1. **`size_bytes` became optional, `schema_version` 1 → 2.** Applying the existing
   section 3 rule ("cannot be measured" must be distinguishable from "0"),
   `WorktreeRecord.size_bytes` and `WorktreeRemovalItem.size_bytes` widened from
   `u64` to `Option<u64>` (front end: `number | null`), and the snapshot schema
   version was bumped. A consumer that reads the old version must reject the new
   one rather than read `null` as `0`.
2. **Appearance modes.** The UI follows the system light/dark preference by default
   and can be pinned to `light` or `dark` in Settings. The pin is written as
   `data-theme` on `<html>`; `system` removes the attribute. Because plain CSS
   cannot share a block between a media query and an attribute selector, the dark
   palette is declared twice, and `src/theme.test.ts` asserts the two copies stay
   identical. `scripts/verify-theme.mjs` checks all six combinations of OS
   preference and choice in a real browser.
3. **The Tauri crate is built through the CLI.** A bare `cargo build` links without
   the `custom-protocol` feature, so the window loads `build.devUrl` and shows a
   blank page when no dev server runs. Use `pnpm tauri build` / `pnpm tauri dev`.
4. **An unmeasurable size stays unknown end to end.** `size_bytes: null` is not
   "0 B" anywhere: totals that omit it are shown as lower bounds (`≥` prefix plus
   a count of unmeasurable items), an unmeasurable Safe artifact still passes the
   display threshold and the default selection, result and history entries keep
   `null` instead of collapsing it, and a plan containing one gains its own
   confirmation reason because the 10 GB threshold cannot be evaluated.
   `src/format.test.ts` pins the formatting, `src/state.test.ts` the selection,
   plan and execution behaviour, and `src/architecture.test.ts` keeps the safety
   derivation out of production code and the schema version in step with the
   Rust core.
5. **The theme verification runs in a real browser.** `pnpm test:theme` builds the
   single-file preview and drives Chrome through all six combinations of OS
   preference and in-app choice, asserting the attribute, the resolved tokens and
   the painted pixels; the run uses a throwaway profile and fails loudly if the
   page never mounts or a CDP call times out.

**Decided (2026-10-13)**

1. **The UI ships a locale switch, and a second locale ships with it.** English
   stays the default and the source locale (D23); `zh-CN` is the first translated
   table. The app follows the system language on first run (`navigator.languages`,
   a `zh` prefix resolves to `zh-CN`) and can be pinned to `en` or `zh-CN` in
   Settings. The choice is persisted, and the `languagechange` event re-detects it
   while `system` is selected. `src/i18n/index.ts` holds the reactive registry
   (`messages` + `applyLocale`), and a test fails when a locale table's keys differ
   from `en.ts`. This closes the "locale switch" open item.
2. **Reason text stays English data (closes the reason-localisation open item).**
   A reason's `text` and `evidence` are scanner output — data, not UI chrome — so
   they are not translated in this change; only UI chrome is localised. Mapping the
   stable `code` to a localised template, with `evidence` kept as data, stays a
   follow-up: it changes this section and section 3, not D9, because the four
   elements (`code` + `severity` + `text` + `evidence`) remain.
3. **The desktop shell runs the real scanner and the real executor.** `scan_project`
   is implemented in `worktree-core`: worktree checks (which already existed) plus
   artifact scanning and boundary detection, assembled into one `ProjectSnapshot`.
   Execution moves items through the system Trash and Git's worktree removal /
   `prune`, re-verifies identity and activity first (D11), runs serially with
   isolated failures (D14), and appends to the local operation log (D15). The
   `src/mock/` snapshot stays for the browser preview only, is always labelled as
   sample data there, and is no longer the desktop shell's data source.
4. **The prototype wording is gone.** The `prototype` / `UI prototype` copy and the
   version note's prototype suffix are removed, and the buttons that used to only
   surface a notice (choose folder, open Trash, open log directory) now perform the
   real action through the Tauri dialog and opener plugins.
5. **One page width, and nothing paints over anything beside it.** Both were
   reported from a screenshot of the build-artifacts page. The width is the content
   pane's own padding (24px) on every page: the welcome, overview, plan, history
   and settings pages were capped at 860px and centred, so their left and right
   edges sat 56px in and moved sideways whenever the user changed view. The general
   rule the layout has to keep: a box never draws outside the box it was put in. It
   was first fixed by giving every column a share of its table and letting each
   cell clip its own content (`overflow: hidden`, an ellipsis where the text is one
   line), because under `table-layout: fixed` a column given no width takes what
   is left over and paints over the cell next door — the verdict badge was sliced
   in half by the reason box beside it. Decision 6 removes the columns that made
   it necessary on the three list pages.
6. **The three list pages are rows, not columns.** Each item is three lines: the
   identity (kind, name or path, and the size and verdict fixed at the right edge
   so they scan vertically), the supporting facts in the words a column header
   used to carry, and the evidence — every reason, tinted by the verdict, not one
   behind a tooltip. This was a user decision after a screenshot showed the
   artifact list reading left-heavy: a path is the one value that cannot be
   shortened without becoming ambiguous, and as one of seven columns it shared a
   horizontal axis with six short fields, so it broke into five lines while three
   columns beside it sat half empty. A row gives the path the whole width, and a
   narrow window now truncates it rather than wrapping it. The overview's rows
   carry no checkbox — that page is a way in, not a place to choose. The cleanup
   plan and the execution result stay tables: their columns are all short and none
   of them holds a path.
   `pnpm test:layout` walks every page in a real browser, in both locales, at the
   app's default window size: it compares each page's margins with the worktree
   page's, and asserts that no row is wider than its container, that no row wraps
   its name over a second line, that the figures stay beside the text rather than
   over it, that no two rows overlap, and that every row paints its reasons. The
   sample snapshot carries a path long enough to wrap on purpose — without it that
   check cannot fail, which is how it was tested.

**Decided (2026-10-12, while building the above)**

These came out of the implementation. Each one either narrows a criterion to what
the shipped design can guarantee, or writes down a choice that would look
arbitrary later.

5. **A size-measurement timeout does not lower a verdict.** P1 criterion 5 asked
   for `Review` when the walk times out. That conflated two different things: the
   verdict is derived from Git facts and the activity window, and neither depends
   on the size. Downgrading an item because a directory was too slow to measure
   would be a false signal, and it would park a genuinely safe item behind a
   threshold the user cannot act on. A timeout now records `size_bytes: null` plus
   a warning, the verdict is untouched, and every total that includes the item is
   presented as a lower bound. `per_dir_timeout` already meant "the size becomes
   unknown"; this is what that means for the level.
6. **The preview and the desktop shell share one component set, so D17's "no
   deletion call" is now a behavioural guarantee.** P3 criterion 3 was static: the
   bundle contained no delete button and no deletion call, asserted by scanning the
   build output. Since the same pages serve the desktop shell, the bundle does
   contain deletion calls, and only a desktop build can reach them. What replaces
   the static check is that in a browser every entry point refuses — `isDesktop()`
   is false, so `invoke` raises before anything else happens — and
   `app.mount.test.ts` mounts the real app in a browser-like environment to assert
   both that the pages render and that a click which cannot work says why instead
   of doing nothing. Scanning the build output is kept for D17's other half:
   nothing in the front end writes files.
7. **`src/mock/` stays, and is labelled where it is used.** P3 criterion 6 asked
   for the sample snapshot to leave production code. The browser preview is part of
   what ships — it is how the pages can be reviewed without a repository — so the
   snapshot stays in the bundle. Instead of being unreferenced it is disclosed: the
   sidebar says the build is a preview, and the pages fall back to the snapshot only
   when there is no desktop to ask. A desktop build never reads it.
8. **One chunk, always.** The single-file preview is a classic script that opens
   over `file://`, so it can neither fetch a second chunk nor contain `import.meta`
   — which Vite emits for a lazily imported module, and which is a syntax error in
   a classic script. `vite.config.ts` therefore sets `inlineDynamicImports`, and
   `src/platform.ts` imports the Tauri packages statically: their module bodies only
   define functions, so importing them in a browser is harmless, and every entry
   point checks `isDesktop()` before touching the host.
9. **On macOS the Trash is reached through `NSFileManager`, not the Finder.** The
   `trash` crate's default routes the request through `osascript` to the Finder,
   which needs Automation access, prompts the first time, and fails outright when it
   is refused — which is exactly what the integration test observed. The executor
   selects the crate's `NSFileManager` method instead: the same recoverable Trash,
   without the extra permission and without the prompt.
10. **Settings, the language choice and the recent-project list persist on the
    device.** `localStorage` only, guarded so the module still loads outside a
    browser, and validated on read (`isLocaleChoice`) so a hand-edited entry cannot
    put the app into a state it does not support. The browser check clears storage
    between its cases, because a theme picked in one case would otherwise still be
    in effect in the next and the "follow system" case would measure the wrong thing.
11. **Interactive elements carry stable hooks for the automated checks.**
    `data-view`, `data-action`, `data-locale` and `data-theme-choice` exist because
    the UI follows the system language: a check that clicks a button labelled
    "Settings" breaks on a Chinese machine, and this repository runs on one. A
    selector is the only thing about a button that a translation cannot change.

**Decided (2026-10-24)**

1. **The disk-hygiene policy is checked from inside the repository, and the report
   never moves a deletion (D24).** `docs/DISK_HYGIENE.md` was a document; it is now
   also a pass over the scan's own worktree and artifact records, plus two more
   questions to the repository's ignore rules and the volume's free space, and one walk per
   cache slot. Fifteen of the twenty-two rules are observable that way. The other
   seven — a second clone, `git clean` that already ran, editor indexes, a session's
   exit, shared-versus-isolated dependencies, "disposable by construction", admission
   before creation — are reported as `not checked` with the audit's own reason.
   Reporting them as met would be D3's failure with a friendlier face: an
   unobservable rule is unknown, and unknown is not a pass.
2. **A rule's level is its worst finding, and a waiver is visible rather than
   absent.** `Ok` means a check ran and found nothing, never a default. A path
   accepted by `.worktree-keep` keeps its record, its evidence and the date its waiver
   expires, and turns `Ok`; hiding it would make a written exception look like
   compliance. The page is a list page like the other four — same row anatomy, same
   `reason` chips — and gained one tone, `reason--neutral`, for `unknown`: tinting an
   unmeasured rule green or red would each be a claim the audit did not make.
3. **The ignore check's exit status 1 is an answer, not a failure.** It is how the
   command says "no rule matches this path", which is precisely the finding the
   ignore rule is about. Only a fatal error (128 — not a repository, an unusable
   index) leaves the question unanswered, and only that becomes a scan warning. The
   first version treated every non-zero exit as a failure and turned a clean
   repository's "no ignore entry yet" into two warnings.
4. **The Trash checks learned two things about the Trash itself.** macOS renames on a
   name collision instead of overwriting, so a second `node_modules` arrives as
   `node_modules 2` — a test that looks for the exact name finds nothing and reports
   "the directory should have landed in the Trash; found []". And a marker shared by
   every fixture in a test binary (`std::process::id()` alone) is a marker that one
   test's cleanup can use to take another test's fixture, which is what made
   `cleanup_execution_real_repo` fail three runs in six. The marker now carries the
   fixture name inside brackets — brackets because the match is a substring test and
   `bundled` is a prefix of `bundled-orphan` — and the lookup accepts the suffixed
   spelling.

**Proposals (reviewed, and settled)**

`docs/proposals.md` records ten proposals and one optional half. Each is now either
implemented or rejected, and that file carries the outcome per item. They came from a
review of the deletion guards in `path.rs` and of the working tree as it stood on
2026-10-12.

Implemented on 2026-10-12:

- **P-1 · the protected-location comparison.** Every comparison that decides
  protection now goes through a case-folded guard key, the list carries both
  spellings of each symlinked location, and the home-root shape is folded on both
  names. `/SYSTEM/Library/CoreServices` and `/private/var/db/x` were accepted before
  this; both are corpus entries now.
- **P-2 · names Win32 reads differently.** A component ending in a dot or a space,
  containing a colon, or naming a device is refused — on Windows only, since no other
  platform has the rules. The predicate is a pure function of `&str`, so its table is
  tested everywhere.
- **P-3 · the home directory by identity.** On Unix it is matched by `(device, inode)`
  as well as by spelling, so a link to it is refused as the home directory. Windows
  identity waits for the D16 verification: a stable file id needs an API `std` does
  not expose, and the spelling and structural guards there are unchanged rather than
  weakened.
- **P-4 · deletion-call hygiene.** Paths reach Git after `--`, and the residual window
  between validation and the Trash move is written down in product plan §6.5.
- **P-6 · released space.** Defined in section 3 of this document, and the pages that
  offer an action say on screen when there is no desktop to carry it out.
- **P-7 · the field contract.** `src/architecture.test.ts` compares the contract
  structs and the reason codes across the two languages; removing a field or adding a
  code on one side alone now fails.
- **P-8 · the Rust gate.** `[workspace.lints]`, `rustfmt.toml`, `rust-toolchain.toml`
  and `pnpm lint:rust`, with `clippy::all` and `clippy::pedantic` denied. The triage
  is done: 332 findings were sorted into ten lints allowed with a written reason and
  the rest either fixed or applied mechanically. `clippy::nursery` stays a warning on
  purpose, because those lints are experimental.
- **P-9 · a routing table.** `AGENTS.md` says where a change belongs.
- **P-10 · check order and corpus size.** The precedence of D10's checks is pinned by
  a test that applies two rules at once, and the corpus floor is its current count.

Rejected:

- **P-1.5 · folding the `/System/Volumes/Data` prefix.** Nothing produces that
  spelling — `realpath('/Users/andy')` is `/Users/andy`, measured on this machine —
  and a path written that way by hand is already refused by the `/System` entry. The
  proposal offered to drop it for the smaller diff.

**P-5** had already landed before this review, in the commit that wired the desktop
shell to the real scanner and the real executor.

A second review pass on 2026-10-12, over the whole of the accumulated work, found four
defects. Each was reproduced before it was fixed, and each fix is pinned by a test that
was checked to fail without the fix:

- **An unmeasurable directory claimed to be empty.** `Measurement::unknown()` carries a
  file count of zero, so the emptiness check read a size timeout as proof that a
  directory held nothing and stamped `af.empty` — a **Safe** reason — onto it. A
  fifty-file directory whose measurement timed out was reported as empty. Emptiness is
  now gated on the measurement having completed, which is the section 3 rule applied to
  a field it had not reached.
- **The credential check was off where it mattered most.** Its entry bound was 2,000,
  while this repository's own `node_modules` holds about 5,800 entries, so the most
  common artifact kind always ended in `cannot_verify` — a `Review` on nearly every
  `node_modules`, which is how a check stops being read. The bound is now 50,000, and
  crossing it is reported as a partial walk with the count it reached instead of as
  either "nothing found" or "unable to look at all".
- **A bundled artifact was reported as deleted when it was not.** `bundled_with_worktree`
  was taken at face value, so an item was logged `Ok` — "removed together with its
  owning worktree" — even when no worktree was removed at all. The audit log recorded
  deletions that never happened, which is the one thing an audit trail must not do. The
  decision now reads the set of worktrees the run actually removed, and an artifact
  whose owner stayed is handled on its own merits.
- **The desktop shell discarded the execution settings.** `execute_plan` filled
  `ExecuteOptions` from `Default`, so the per-directory measurement budget the user set
  governed the scan and was then replaced by a hard-coded 30 s during execution. Both
  budgets now travel from the front end, and the scan and the re-check measure the same
  directories with the same numbers.

**Decided (2026-11-01)**

1. **The merge check answers against the remote default branch, and a squash merge
   counts as merged.** Two defects and one gap, found by running the scanner against
   a developer machine holding 359 worktrees (389 GB).

   `detect_default_branch` prefers `refs/remotes/origin/HEAD` and strips it to the
   short name; `merge_base_is_ancestor` then passed that bare name to
   `git merge-base --is-ancestor`, which resolves it to `refs/heads/main` first. The
   `origin/<name>` candidate its own comment described as the reason the fallback
   exists was therefore unreachable — the local branch always answers 0 or 1 and the
   loop returns on the first answer. Local `main` trailed `origin/main` by 6 to 1336
   commits in five repositories, and 116 of 199 clean-and-pushed worktrees were
   reported `wt.unmerged` when they had been merged. The error ran the other way too:
   one worktree was called `Safe` because its HEAD sat in a local-only `main` commit,
   which is the direction D3 forbids. The candidates are now `origin/<name>` then
   `<name>`, so a repository with no remote still falls back to the local branch
   (`merge_check_falls_back_to_the_local_name`), and
   `the_remote_default_branch_answers_before_the_local_one` cans the local branch as
   "not an ancestor" and requires a merged verdict — which can only come from the
   remote name having been asked first.

   The second defect is squash merges: `merge-base --is-ancestor` answers "is this
   commit in the default branch", not "is this change in it", and GitHub's default
   strategy rewrites the commit. 11 of 33 branches reported `wt.unmerged` were fully
   absorbed. `commits_absorbed` then asked `git cherry` (superseded 2026-11-25: the
   content check is the absorption answer), and
   emits `wt.absorbed` at `Safe` — a command's answer, not a judgement about a diff.
   `WorktreeRecord.absorbed_into_default` carries the fact separately from
   `merged_into_default` because they are different facts, and `wt.no_upstream` treats
   an absorbed branch as merged. §5's decision table gained the row, and every locale
   table gained the message. The revert hole was initially accepted rather than
   closed: a commit applied and then reverted still matches its patch-id, so the detail
   shows the count and the ref it was compared against, not a claimed commit. Decision
   3 below closes it with the content comparison, and the 2026-11-11 decision gives
   the content-changed case its own reason code.

   Tiers C and D of `docs/WORKTREE_TRIAGE.md` stay out of the core: they are
   judgements about a diff's value, and 19 of the 22 branches that survived the
   ancestry and patch checks carried real code. A worktree keeps going to `Review`
   for uncommitted changes even when the changed file is `Resources/Info.plist` — one
   such file turned out to drop `NSMicrophoneUsageDescription` and add
   `CFBundleDocumentTypes`, which is authorship, not a version stamp.

2. **The worktree page says when the repository will refill.** A cleanup pass that
   leaves the cause in place is a cleanup the user repeats next month and concludes
   did not work. When the disk-hygiene audit reports any rule at `violation`, the
   worktree page carries a warning banner above the list with the count and a link to
   the hygiene page. The count comes from `hygiene.rules` — the same list the hygiene
   page and the nav badge count — and the banner decides nothing about deletion; it
   only says why the pile will come back.

3. **The activity window is three days, and a reverted change is no longer called safe.**
   Two follow-ups to the decision above, both chosen after measuring what the tool
   would and would not have selected on a real machine.

   The window dropped from seven days to three. It exists to catch work someone is in
   the middle of, and a merged branch touched three days ago is finished — the merge
   ends the work, not the calendar. On the same 184 otherwise-safe worktrees, seven
   days held 69 of them back, every one merged and none being edited. The value is
   now `DEFAULT_ACTIVITY_DAYS`, and it no longer feeds `HygieneOptions::idle_days`:
   `docs/DISK_HYGIENE.md` fixes T3 at seven days, and the two numbers answer different
   questions ("is someone working here" versus "has this been abandoned"). Sharing
   them meant a change to one silently rewrote the other against its own policy
   document; `hygiene::IDLE_DAYS` is now passed explicitly.

   The revert hole in decision 1 is closed (the patch-id mechanism itself was later
   superseded by the content check, 2026-11-25). `git cherry` compares patch-ids, and a
   patch-id survives a revert — the applying commit still matches after another commit
   undoes it — so matching the patch proved only that the patch *had been* applied.
   `content_still_present` now asks whether the default branch holds the same content
   for the files the branch touched (`git diff <head> <target> -- <that file list>`,
   the list coming from `<target>...<head>`). A revert makes the two sides differ; the
   patch answer remains `wt.absorbed`, the content answer is
   `wt.absorbed_content_changed` at `Review`, and the overall verdict is `Review`.
   The reason carries both halves so the reader can see that the patch matched and the
   content did not. The comparison is deliberately strict — if the default branch
   changed one of those files again after the merge, the answer is "cannot confirm",
   which costs a re-read instead of a silent deletion — and it refuses to confirm past
   200 touched files rather than build a command line it cannot reason about.

**Decided (2026-11-11)**

1. **A recent commit on a clean, already-merged worktree is attention, not a
   verdict.** `last_updated_at` still carries the HEAD time to the detail panel, but
   `wt.recent_activity` is emitted only when something could still be lost: the
   worktree is dirty, untracked, or its work is not in the default branch. Measuring
   the previous rule on one machine put 47 clean-and-merged worktrees in `Review`
   for no reason beyond a commit inside the three-day window.

2. **Unpushed commits are a branch fact, not a worktree fact.** Worktree removal
   keeps every branch ref, and the product never runs `git branch -d`, so `ahead > 0`
   cannot make the directory unsafe. The append-only rule forbids changing the old
   `wt.unpushed` code from `Unsafe` to `Review`, so `wt.unpushed` is deprecated and no
   longer emitted, and the new `wt.unpushed_branch` is the `Review` code: it is not
   emitted at all when the work is already merged or absorbed, and its evidence names
   the upstream and says the ref is kept. This is the same reasoning that removed
   `wt.stash` from the verdict: the thing that could be lost lives outside the
   directory being deleted.

3. **A deleted upstream does not hide the file counts.** Git omits `# branch.ab` when
   the upstream ref is gone, but still prints the changed and untracked entries. The
   old code skipped the whole status block, so a dirty worktree became a `Review`
   `cannot_verify` with `dirty_files: 0` — the wrong direction. The counts are now
   read from the same output; only the ahead/behind answer is unknown, and it adds
   `wt.cannot_verify` only when the work is not already merged or absorbed.

4. **Absorption keeps its patch-id meaning, and a content change has its own code.**
   **Superseded 2026-11-25:** absorption is now the content answer; a difference is
   `wt.unmerged` at `Review`, and `wt.absorbed_content_changed` is retained only for
   old audit logs. The paragraph below is the record of the earlier decision.
   `wt.absorbed` still means "every commit has an equivalent patch in the default
   branch" and stays `Safe`; the append-only rule forbids redefining it as "patch and
   content". When the patch-id matches but the files changed afterwards,
   `absorbed_into_default` stays `true`, `wt.absorbed` is emitted, and
   `wt.absorbed_content_changed` was emitted beside it at `Review` (superseded
   2026-11-25: absorption is now the content check, and a difference is `wt.unmerged`). The Review reason
   is what keeps the overall verdict out of `Safe`. It is not `wt.unmerged`, which
   claimed something the check did not establish, and not a revert, which a tree
   comparison cannot distinguish from an ordinary edit.

5. **The worktree verdict checks credentials too.** Worktree removal deletes
   ignored files, so a clean worktree can still contain the one thing that must not be
   destroyed silently. When the tracked files are clean, the root is walked with the
   same name table as `af.credentials`, including `.env` variants and names ending in
   `.env` such as `production.env`, skipping the recognised artifact directories
   (the artifact scanner checks those) and the reproducible dependency and build trees
   such as `.build/checkouts` and `SourcePackages`. A hit is `wt.credentials` /
   `Unsafe`; a partial walk is `Review`; a credential-looking file Git tracks does not
   block, because it is in the repository, not in the directory being deleted. A
   nested checkout inside the worktree is inspected against its own Git state before
   a credential hit is judged: if it is clean, ignored by the parent, remote-backed,
   free of local-only commits, stashes and ignored credential files, it is recorded
   as positive `wt.reproducible_checkout` and skipped; otherwise the ordinary
   credential check still applies.

6. **A default branch containing `/` is still asked as `origin/<name>`.** The prefix
   test was `contains('/')`, which read `release/2.0` as if it were already
   remote-qualified. Both the ancestry and the patch check now use
   `starts_with("origin/")`, so `release/2.0` is asked as `origin/release/2.0` first.

**Decided (2026-11-05)**

1. **The desktop app updates itself (D25).** `tauri-plugin-updater` reads
   `latest.json` from the project's own release page; the artifact is verified
   against the public key that ships in `tauri.conf.json`, and an artifact that
   does not verify is refused. The check runs once per launch, silently, and the
   Settings page carries the whole path: check, download with a progress
   percentage, install, restart. `src/update.ts` holds the state machine and
   `src/update.test.ts` covers it. Nothing else in the app talks to the network,
   which is what D15 already said about the log.

2. **The version has one source.** `package.json` is the only file that writes
   the version down; the build injects it (`vite.config.ts` → `__APP_VERSION__`),
   the interface shows it, and `src/version.test.ts` fails when the manifests
   disagree. It used to be five places, and a release that forgot one shipped an
   app claiming a version it was not.

3. **A release is a tag, a workflow and a person.** `.github/workflows/release.yml`
   builds the two platforms, signs them, writes `latest.json` from the
   signatures the build produced, and creates a **draft** release. Publishing is a
   human act: the artifact is installed and checked first. `docs/RELEASE.md` has
   the checklist, the secrets and the manual passes that a machine cannot do.

4. **The packaging is explicit per platform.** `tauri.macos.conf.json` builds a
   universal `.app` and a `.dmg` and declares macOS 11.3 as the floor (the
   front end is compiled for Safari 16, and a WebView older than that renders a
   blank window); `tauri.windows.conf.json` builds one NSIS installer for the
   current user, because MSI cannot update itself. The updater's feed publishes
   the same universal macOS archive under both architecture keys.

**Decided (2026-11-20)**

1. **The Windows release is a window program, not a console program.**
   `src-tauri/src/main.rs` carries
   `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`. Without it the
   binary links as a console program, Windows creates a console for it at every launch,
   and Windows 11 draws that console in Windows Terminal — which is what a reader saw
   right after installing, because the installer's finish page starts the app. Every Git
   child is started with `CREATE_NO_WINDOW` for the same reason from the other side: a
   GUI-subsystem parent has no console to hand down, so each call would otherwise open
   one of its own. Debug builds keep the console, which is where `pnpm tauri dev` writes
   its logs.

2. **The test suite is part of the gate, and it counts itself.** `cargo test -p
   worktree-core` now runs on macOS in CI, which is what P0.1 has said since the
   beginning and what the workflow never did. Running it anywhere but macOS first
   required fixing the fixture that dated the trees: `backdate_tree` opened each
   directory with `File::open`, which on Windows needs `FILE_FLAG_BACKUP_SEMANTICS`,
   and set its times through a read-only handle, which `SetFileTime` refuses without
   `FILE_WRITE_ATTRIBUTES`. Both failures were swallowed, so every directory kept the
   mtime it was created with and sixty tests on Windows judged a thirty-day-old
   fixture as changed today — the tree was never moved out of the activity window, and
   the verdicts came out `Review` instead of `Safe`. The helper now lives in one place
   per crate (`crate::testing`, and `tests/common` for the integration tests) and
   panics when it cannot date a file, because a fixture that silently keeps today's
   mtime does not test what it says it tests. The Windows job runs the suite too.
   Getting it green there meant building the fixtures instead of typing them: the
   tests said `/Users/andy/…` and on Windows that is not an absolute path, so
   `accepts_an_ordinary_project_path` and eleven neighbours asserted `NotAbsolute`
   before reaching the rule they were about — they now hang off `project()`, one
   helper that answers `C:\Work\MySrc\proj` or `/Users/andy/MySrc/proj`. The corpus
   generator gained the same root; without it twenty thousand samples measured the
   absolute-path check and accepted none. Two tests stay Unix-only, and say so where
   they sit: the `/usr/local` exception exists only in the Unix half of
   `protected_location`, and the ordering cases that need a protected path are pinned
   through `/System`, while on Windows that list comes from `%WINDIR%` and friends.
   The Windows half of check 6 — a drive root, and the directories the environment
   names — is its own test, added with this change.

**Decided (2026-11-25)**

1. **The Git transport runs in-process.** The app links libgit2 through the `git2`
   crate for every read (worktree list, status, refs, diff, merge-base, stash,
   ignore/tracked checks) and gix for the one operation libgit2 does not expose,
   recursive worktree removal. No `git` program is spawned; there is no Xcode
   Command Line Tools requirement and no Git for Windows requirement. The transport
   uses an isolated config that carries only the status-relevant `core.*` settings
   (`core.autocrlf`, `core.eol`, `core.ignorecase`, `core.filemode`, `core.symlinks`)
   read from the effective config. The checkout already reflects those settings;
   ignoring them made a clean Windows worktree with CRLF look dirty when Git for
   Windows used `core.autocrlf=true`. Every other machine setting, including ignore
   files, hooks paths and filters, stays out of a verdict; the repository's own config
   still overrides the isolated values. `ProcessGitRunner` remains as the CLI oracle
   for differential tests, not as a shipping path.
   The compatibility layer renders only the porcelain the existing parsers consume;
   `tests/git_transport_parity.rs` runs both transports on one repository and
   compares the parsed facts. This keeps the decision tables, reason codes and
   canned tests intact while the transport changes.

2. **Absorption is the content answer.** A branch that is not an ancestor of the
   default branch is `wt.absorbed` only when the files it changed relative to the
   merge base hold the same content in the default branch. A difference is
   `wt.unmerged` at `Review`, never `Safe`. The patch-id answer and
   `wt.absorbed_content_changed` were retired with the in-process transport: libgit2
   has no patch-id API and a second patch-id implementation would be a new source of
   verdict drift. Both codes remain in the enum so older audit logs still render,
   and are never emitted again. `docs/PRODUCT_PLAN.md` §5, `docs/WORKTREE_TRIAGE.md`
   and the locale tables say so.

3. **A prunable worktree with no HEAD is still prune-safe.** libgit2 cannot open a
   worktree whose checkout is gone, so the worktree list has no HEAD for it. A
   verifiably gone directory with `prunable` takes the prune-only channel and does
   not gain `wt.cannot_verify` merely because the informational merge question
   cannot be asked. The `wt.prunable` Safe reason is the guard.

4. **The ignore check preserves the CLI answer.** `git check-ignore` without
   `--no-index` does not report a tracked path as ignored, even when a pattern
   matches it; the in-process check consults the index and returns the same answer.
   The artifact channel uses that boolean; the hygiene L5 check passes
   `--no-index` and reads the matching rule and line from the repository's own
   `.gitignore` or `.git/info/exclude`. `docs/DISK_HYGIENE.md` §8 and its Chinese
   translation say what the audit reads.

5. **The gate has one documented unsafe boundary.** `git2::opts::set_search_path`
   is unsafe in the binding; it is called once, before any repository is opened,
   inside `configure_libgit2` with the safety argument beside it. Nothing else in
   the workspace uses `unsafe`. The gate keeps `unsafe_code = "deny"`; the local
   `#[allow(unsafe_code)]` is the single exception.

6. **Build and licensing follow the linked libraries.** The vendored libgit2 build
   needs `cmake` and a C compiler on macOS and Windows; the release script checks
   for `cmake`. libgit2 is GPL-2.0-only with a linking exception, and gix/git2 are
   MIT OR Apache-2.0; the license texts ship in `public/licenses/` and are listed
   in `ATTRIBUTION.md`.

**Decided (2026-12-21)**

1. **The CLI is `wtc`, and it is a thin adapter over `worktree-core`.** The
   desktop binary is still `worktree-cleaner`, so the CLI cannot share that name
   in the same workspace. `crates/worktree-cli` provides `scan` (read-only
   `ProjectSnapshot` JSON), `plan` (the desktop selection rules over a
   snapshot), `clean` (only a plan object, through the existing executor and
   re-check), `workspace`, and `skill`. `scan --json` writes to stdout and
   `--output <file>` writes the same JSON to a file; `plan` and `clean` follow
   the same convention. Exit codes are 0 success, 1 operation failure (including
   an unwritten audit log), 2 invalid arguments or safety refusal, 3 path/file
   not found, 4 not a Git repository, 5 permission denied. The D13 gate counts
   bundled artifacts as possible independent deletions because the executor
   deletes them on their own when their worktree is skipped or fails. This
   closes P2 and the CLI half of P3/P4 without changing any decision table.
2. **The agent skill is one file.** `skills/worktree-cleaner/SKILL.md` is
   embedded by the CLI with `include_str!` for `wtc skill` and imported by the
   front end with Vite `?raw` for the copy button; `src/skill.test.ts` checks
   the three copies are one. README documents installing the CLI from a release
   binary (or building from source) and copying the skill without the app.
3. **The desktop app bundles the CLI as a sidecar and installs it locally.**
   `bundle.externalBin` carries `wtc`; `scripts/stage-cli.mjs` builds it for the
   Tauri target (both thin architectures and the `lipo` universal binary for
   `universal-apple-darwin`) before dev/build and before the Rust gate. The
   Settings **Install CLI** button writes a small launcher calling the bundled
   binary at `~/.local/bin/wtc` on Unix (so app updates update it), and copies
   the bundled `wtc.exe` to `%LOCALAPPDATA%\Worktree Cleaner\bin\wtc.exe` on
   Windows (a Store package's install directory is versioned, so a stable copy
   is used). It reports whether the folder is on the app's inherited PATH,
   refuses to overwrite a foreign Unix launcher or an unowned Windows copy, and
   is disabled in the sandboxed Mac App Store build, where the host command
   refuses it too. No network request is added; D25 stays "the update check is
   the only request". **Copy skill** copies the embedded document to the
   clipboard. Release assets gain `wtc-macos-universal` (the signed sidecar
   copied unchanged) and `wtc-windows-x86_64.exe`; the MSIX layout copies the
   sidecar alongside the main executable.
4. **A snapshot from a newer schema is refused with an upgrade message.** The
   CLI inspects `schema_version` before deserialising, so D20 holds on this
   reader as well as in the UI: a higher version says to upgrade, a lower one
   says to scan again.

**Open**

1. **How to verify the Windows Recycle Bin path**: D16 requires separate verification
   per platform. The Windows CI now moves a real fixture through the system Recycle
   Bin. The remaining record is the installed app's delete, find and restore pass on
   a real Windows machine; how Form A / Form B retain that record is still open.
2. **How Form B's daemon is distributed**: as a `worktree-cleaner serve` subcommand
   (single binary) or as a separate executable.
3. ~~**Where `snapshot.json` is written**~~ **Resolved 2026-12-21**: `wtc scan
   --json` writes it to stdout; `--output <file>` also writes the same JSON to a
   named file, and `wtc plan`/`wtc clean` use the same convention.
4. ~~**Whether an artifact directory holding credential files should be blocked
   outright.**~~ **Resolved 2026-10-12**: it is blocked outright, by a new
   `af.credentials` code. The open question was whether to widen
   `af.authored_content`'s evidence instead, and the answer is no: credentials are
   usually Git-*ignored*, so the untracked-content check cannot fire for them and the
   two conditions are genuinely different. The walk also descends: an integration test
   found that a `.env` written one directory below the candidate — the ordinary case —
   was missed by a check that only read the top level, so the check now recurses under
   a fixed entry bound and reports crossing that bound as `Review` rather than as a
   pass. What stays open: a secret whose name gives nothing away (`config.json` holding
   an API key).
5. **The one thing the automated checks cannot reach.** Driving the native folder
   picker, the system Trash and the worktree removal in the packaged app needs a
   human at the keyboard: the checks in this repository can dock the window and
   screenshot it, but not click a button in another process. The Rust integration
   tests cover the executor and `pnpm test:theme` covers rendering, so what is left
   is one manual pass on a real machine — opening the app, choosing a repository,
   and confirming the picker appears.
