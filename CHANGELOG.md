# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.2] — 2026-12-20

### Changed

- **The Microsoft Store build is now MSIX and the Store owns its updates.** The
  package uses the Partner Center identity, is packed by `winapp`, and is
  re-signed by Microsoft. The `microsoft-store` channel makes no GitHub update
  request, and the Store-managed price can be set to 0.99 with a scheduled 1.99
  restore. The abandoned EXE/MSI draft is not submitted.
- **The product now describes the whole development disk, not only Git
  worktrees.** The name and promotion stay Worktree Cleaner, and worktrees remain
  the deepest surface. The plan defines separate, opt-in surfaces for the other
  generated data that coding agents and development tools leave behind. No new
  deletion path ships until that surface has its own evidence, re-check, executor,
  and tests; session histories, credentials, and evidence stores are never cache
  records.
- **The plan records the surface priorities from a real cleanup.** A 926 GB macOS
  cleanup showed that a 209 GB logical Chrome clone released about 2 GB, that old
  simulator runtimes were a large real win, and that agent data mixes caches with
  session evidence. The plan now orders work as surface framework, measurement
  truth, simulator runtimes/devices, agent tool data with tagged-cache cleanup,
  more package caches, then container and VM data with narrowly scoped cleanup.
- **A shared cleanup-surface boundary now exists.** Every surface keeps its own
  records, evidence rule, plan, re-check, and executor; a plan cannot cross
  surfaces. A new surface can start read-only when its deletion evidence is not
  yet proven.
- **macOS simulators are a cleanup surface.** The Simulators page reads
  `simctl list --json`, separates runtimes from devices, and marks a booted,
  recently used, or unknown-age item Unsafe. Only explicitly selected items are
  deleted, only through `simctl`, and the page says the action is permanent.
- **Tool data can clean only proven caches.** A reader chooses a tool directory;
  the page lists its immediate children and can move a Safe child with a valid
  `CACHEDIR.TAG` signature to the system Trash. Session, transcript, memory,
  credential, and evidence directories are omitted; unknown children stay read-only.
- **More package-manager caches are known.** The system-cache table now includes
  pip and the default Go module cache on macOS and Windows, in addition to the
  existing npm, pnpm, Cargo, SwiftPM, Playwright, Homebrew, and uv roots. Xcode
  `SourcePackages` remains inside the existing DerivedData root instead of
  becoming a second entry for the same bytes.
- **Logical size is now stated as logical.** Result and plan copy no longer calls
  the sum of file lengths "freed space"; the result page explains that APFS
  clones, hard links, compression, and deduplication can release less.
- **Docker shows its report and can remove selected stopped containers.**
  `docker system df` remains read-only, and `docker ps -a` lists individual
  containers. Only explicitly selected stopped containers can be removed with
  `docker rm`; the action is permanent and confirmed. Images, volumes, build cache,
  and broad `docker system prune` remain candidates.
- **Virtual machines can move explicitly selected items to the Trash.** A reader
  chooses a folder, selects an item, confirms the machine is shut down, and the
  item moves to the system Trash after a fresh metadata check. A recognised
  extension alone is never a deletion decision; a native in-use check remains
  open.

### Fixed

- **Worktree scans no longer report a missing checkout as a size timeout.** A
  prunable worktree whose directory is gone is reported as prunable instead of
  as a 30-second size timeout. Timed-out size walks stop at their deadline, and
  worktree sizes are measured by up to four workers so one large tree does not
  starve the rest of the scan.

## [0.5.1] — 2026-11-29

### Fixed

- **Windows updates are included in the release feed.** Tauri's current NSIS
  build produces the signed updater as the normal `-setup.exe` rather than a
  separate `nsis-updater` file. The release script now publishes that signed
  artifact under both the installer and updater names, so `latest.json` keeps its
  `windows-x86_64` entry and Windows users can update.

## [0.5.0] — 2026-11-29

### Changed

- **Update checks follow the distribution channel.** The direct GitHub build and
  the Microsoft Store EXE/MSI build check the project's release feed; the Mac App
  Store build makes no update request and is updated by the App Store. The channel
  is baked into the bundle, so Settings shows the right source and hides the check
  button where the store owns updates.
- **The Microsoft Store package is prepared.** The Windows store build uses the
  offline WebView2 installer, a quiet per-user install, no language dialog, and a
  silent-uninstall hook; the release tooling keeps the Store installer separate
  from the signed updater installer. Store users still update through the GitHub
  release feed, because Microsoft Store does not update EXE/MSI apps.

## [0.4.0] — 2026-11-28

### Changed

- **Selecting a repository finds its local clones.** Discovery now searches the
  selected repository's parent folder for independent clones whose `origin` remote
  matches, folding `https`, `ssh` and `git@` spellings. The result is a repository
  list; each row still opens the ordinary one-repository scan. Linked worktrees and
  repositories without `origin` are not expanded.
- **The repository list can scan all found clones in one action.** Each repository
  is scanned into its own snapshot, the list shows progress and per-repository
  counts, and a failure in one repository does not stop the others. Opening a
  result does not rescan, but cleanup remains one confirmed plan per repository;
  the snapshots are never merged.
- **A redundant clone can be removed as a whole.** The overview offers a separate
  clone-level action when the main worktree is clean and every linked worktree is
  Safe. It runs the clone root's path guard before anything moves, removes linked
  worktrees through Git, re-checks the main worktree, and moves the whole clone to
  the system Trash; a failed linked removal or a protected clone root leaves the
  main clone in place. The main worktree remains protected from ordinary cleanup.
- **Review worktrees are grouped by what removal can lose.** The clean/no-untracked
  and untracked groups can be selected with one explicit action; recent activity,
  detached HEAD, an index lock, and unfinished checks stay per row. The cleanup
  plan groups the same records and folds long clean groups. Nothing is selected
  automatically, and the execution re-check is unchanged.
- **Safe items can be selected again after a run.** The overview offers
  "Select all Safe items" when the selection is empty, and the build-artifacts
  page has the same action. It adds Safe items without clearing a Review choice.
- **A clean worktree no longer needs a merged branch when only replaceable content
  is left.** `wt.reclaimable_clean` keeps the branch ref and promotes the worktree
  to Safe when every ignored entry is a Safe artifact record, a verified
  reproducible nested checkout, Finder's `.DS_Store` metadata, a zero-byte file, or
  an empty directory. It never overrides a credential, dirty or untracked file,
  active lock, incomplete check, or another worktree. The executor repeats the proof
  with a fresh artifact scan.

### Fixed

- **A clean, remote-backed nested checkout no longer blocks a worktree.** A local
  dependency checkout inside an ignored directory can carry a tracked
  `.env.example`; the credential walk used to see only an ignored credential file.
  It now verifies the nested checkout's own Git state and records
  `wt.reproducible_checkout` when the checkout is clean, ignored by the parent,
  remote-backed, free of local-only commits or stashes, and free of ignored
  credential files. The rule is based on Git facts, not on a directory name.
- **Environment-first dotenv names are credentials.** `production.env` and other
  names ending in `.env` now match the credential table. A worktree holding one is
  `Unsafe` instead of an unclassified Review, so a group action cannot delete the
  local secret.
- **Removing a whole clone works on Windows.** Git for Windows marks the object
  files under `.git/objects` read-only, and the shell refuses to recycle a tree
  containing them with `access denied to the source`. The mover now clears the
  read-only attribute after that exact refusal and retries, so the clone still
  leaves as one recoverable Recycle Bin entry instead of failing.

## [0.3.0] — 2026-11-28

### Fixed

- **A repository is listed once, even when several of its linked worktrees sit
  below the selected root.** The shared `git worktree list` is folded into one
  repository row, so its worktree count is no longer repeated for every member.
- **Dependency checkouts no longer appear as local repositories.** Workspace
  discovery stops at `CACHEDIR.TAG` build roots and skips `checkouts`,
  `SourcePackages` and temporary CI trees, so SwiftPM's per-build copies of
  Sparkle or Sentry are not offered as projects to scan.
- **A portable Git's checkout settings are read.** libgit2 looks for a system
  config only under ProgramData and Program Files, so the Git that another
  application ships beside its own executable was invisible: its
  `core.autocrlf=true` was missed and every CRLF worktree read as modified. The
  installation on `PATH` is now consulted too, by reading `<prefix>/etc/gitconfig`
  without starting the program.
- **A credential is a secret, not a name.** A directory named `credentials` is read
  rather than matched, and a `.pem` is decided by its content: a public certificate
  bundle such as botocore's `cacert.pem` no longer makes an artifact `Unsafe`, while
  a private key still does. In a system cache a credential hit is `Review`, not
  `Unsafe`: the evidence names the file, and the reader confirms before selecting it.
- **A tagged root inside the repository is not counted twice.** A direct scan
  searches the repository itself, so its own `target/` arrived from the artifact
  walk and from the build-cache walk; both were selected and the confirmation
  promised the same directory and its bytes twice. A build-cache record the
  artifact walk already covers is left to the artifact channel.
- **A discovered repository keeps one spelling.** Workspace discovery and
  build-cache scans write their paths with the host's separator instead of mixing
  the `/` the user typed with the `\` they appended, and the recent-project list
  treats two spellings of one Windows directory as one project.

### Changed

- **Repositories are ordered by worktree count.** A developer root with many
  worktrees puts the busiest repository first; an unknown count stays last.
- **Data lists use their own descending order.** Worktrees and build artifacts
  are largest first, artifact groups and plans are ordered by size, history stays
  newest first, and an unknown numeric value is listed last instead of being
  treated as zero or infinity.
- **Git is built in.** The app reads repositories through libgit2 and removes
  worktrees through gix; it no longer spawns `git` or needs the Xcode Command Line
  Tools on macOS or Git for Windows on Windows. Machine configuration is isolated
  except the status-relevant core settings the checkout already reflects (line
  endings, case folding, file mode, symlinks), so a clean Windows worktree checked
  out with `core.autocrlf=true` is not reported as dirty. Ignore rules and hooks
  still cannot change a verdict.
- **Absorption is a content check.** A branch is `wt.absorbed` when the files it
  changed relative to the merge base hold the same content in the default branch;
  a difference is `wt.unmerged` at Review. The patch-id answer and its
  `wt.absorbed_content_changed` companion are retained only so older audit logs
  still render.
- **Trash bytes are not called freed.** The result page now separates worktree
  bytes that are already free from artifact bytes waiting in the Trash, and names
  the total only after the Trash is emptied.

### Added

- **Generated build caches can be inventoried and cleaned.** The ordinary scan also finds directories carrying `CACHEDIR.TAG`, such as
  SwiftPM's per-build roots, and the progress page names that step. A repository
  opened from a workspace searches the workspace; a direct repository scan
  searches the repository and a few parent folders, so selecting only the repo
  still finds caches kept beside it. Only selected roots move to the Trash after
  a re-check. The reader does not have to identify
  or type a cache path, or start a second scan. Selected build caches also appear
  as a separate channel on the project confirmation, so one confirmation covers
  both while the executors and re-checks stay separate.
- **SwiftPM build directories are visible.** `.build` is now a recognised artifact
  with `Package.swift` as its rebuild proof, so a Swift worktree no longer hides
  its build cache from the cleanup plan.
- **Workspace discovery.** A folder that is not a Git repository can list the
  repositories below it without scanning or deleting them; choosing one starts
  the ordinary one-repository audit.
- **A separate system-cache inventory.** Known cache roots can be reviewed and
  moved to the Trash through their own plan. Unknown cache owners stay at Review,
  and Docker data, CI state and Application Support are deliberately outside the
  surface.
- **The result page names the largest items.** Skipped or failed rows are ranked
  first, so the reader knows what to inspect; otherwise the largest handled items
  are shown. Review and unsafe rows, and skipped result rows, can be revealed in
  Finder or File Explorer.
- **Unknown agent labels explain themselves.** The worktree list says when neither
  the path nor the branch carries an agent marker, without guessing.

## [0.2.1] — 2026-11-21

A copy release: the interface keeps the actions a reader can take, and drops the
implementation detail behind them.

### Changed

- **Implementation detail left the interface.** The scan page no longer explains
  its per-directory time limit, total scan time limit or Git commands; the
  worktree and artifact lists no longer print their data source or detection
  rules; the disk-hygiene page no longer cites its policy document. “Scan
  incomplete” and “size unknown” remain as states the reader must see.
- **Affordances stayed.** “Click to scan”, the drag-and-drop hint, the selection
  hint, the rule summaries, the pre-run checks and the permanence warnings were
  kept, shortened to one line where possible.
- **Commands became outcomes.** `git worktree remove`, `git worktree prune`,
  `--force`, `dry run`, `JSON`, `merge-base` and the path-validation list are gone
  from user-facing copy. The plan still carries the exact command as evidence, and
  the result table still names the reason a selected item was skipped.
- **Settings labels say what the reader chooses.** “Per-directory timeout”,
  “Total scan budget”, “Activity window” and “Artifact display size threshold”
  became “Time limit per directory”, “Total scan time limit”, “Quiet period” and
  “Minimum artifact size”.

### Fixed

- **Singular counts read correctly.** Messages that take a count now write
  “1 worktree” rather than “1 worktrees” where the sentence names the noun.

## [0.2.0] — 2026-11-20

A release about the first screen and the words on it: the welcome page returns to
the composer-first order on a white canvas, and path examples now name the system
the reader is on.

### Changed

- **The welcome page leads with the scan field.** The path field, the folder
  picker and the scan button come first, the three assurance cards follow, and the
  explanatory copy sits after them. The light canvas, sidebar and cards are white
  again, as the design calls for.
- **Path examples follow the host.** The path field and the extra-paths hint show
  `/Users/you/repo` on macOS and `C:\Users\you\repo` on Windows. A home directory
  is displayed as `~` on macOS and `%USERPROFILE%` on Windows, and the settings
  hint no longer claims macOS-only defaults.
- **The copy says what the field takes.** The placeholder names an absolute path,
  and the drop hint names typing a path and choosing a folder before the drag
  alternative. Sentence-ending periods are gone from the interface copy, the mock
  warnings and the one user-visible core message; dots inside paths, commands and
  versions stay.

## [0.1.2] — 2026-11-20

The first release after a real cleanup ran on Windows, and most of it comes from
reading that run's log: two of its lines contradicted each other, and following
them back found a scan that counted some directories twice and a removal that
reported success without emptying the directory.

### Added

- **The plan is written down.** The history page records the plan as it stood when
  it was reviewed — how many worktrees and artifact directories, and the total it
  promised — so a cleanup can be compared with its outcome afterwards instead of
  being reconstructed from the count on the confirmation line. A plan copied as
  JSON is recorded too.

### Fixed

- **A directory could be counted twice and offered for deletion twice.** Every
  worktree inside the project — the usual `.worktree/` layout — was walked twice,
  once from the project root and once from its own, and the two spellings of one
  path were never recognised as the same directory. The plan then held two
  entries for it (13.35 GB of the 26.81 GB that run promised), moved it once, and
  logged "vanished" for the entry behind it. Each worktree is walked once now, and
  an artifact inside a worktree that is also being removed is folded into that
  removal rather than scheduled again.
- **`git worktree remove` could report a removal it had not finished.** Git exits 0
  after deleting every file it can, and on Windows a directory holding entries it
  does not follow — a pnpm `node_modules` is a stack of reparse points — survives
  that pass. The result line now says `worktree.remnants`, and the next scan
  reports what is left, instead of claiming the directory was gone.
- **No terminal window on Windows.** The release binary was linked as a console
  program, so Windows gave it a console, and Windows 11 draws a console in Windows
  Terminal — a window opened at every launch, including the one the installer starts
  when it finishes. The release build is now a window program, and every Git call it
  makes asks for a console without a window, so a scan does not open one either.

## [0.1.1] — 2026-11-19

A one-line release whose real purpose is to give the update path something to
find: this is the first build that a published 0.1.0 can discover, download,
verify and install.

### Changed

- The privacy line under **Settings → Updates** now says what the check does not
  send — anything about the reader or their files — instead of the vaguer
  "nothing is uploaded".

## [0.1.0] — 2026-11-19

The first release. What it does, and what a reader has to know before installing
it.

### Added

- **The scan.** Every Git worktree of a repository, found through standard Git
  metadata rather than through any agent's directory layout, with its branch,
  status, last commit, upstream and merge state.
- **The artifact scan.** The usual build-artifact directories, measured with a
  timeout per directory, and judged by what they contain.
- **The verdicts.** *Safe to delete*, *needs review*, *must not delete* — each
  with the reason and the evidence behind it. An item that cannot be verified is
  never counted as safe.
- **The cleanup plan.** Everything that will be touched, shown before anything
  is touched, with the items that need a typed confirmation called out.
- **The disk-hygiene audit.** A report against the policy in
  `docs/DISK_HYGIENE.md`. It never influences a deletion decision.
- **The audit log.** Every deletion and every action, written locally in plain
  text and never uploaded.
- **Automatic updates.** The app checks the release page at launch, says which
  version it found, and downloads and installs it on request. Every artifact is
  signed, and an artifact that does not verify is refused.
- **English and Simplified Chinese**, following the system language by default.

### Notes for the reader

- **Git has to be installed.** The tool asks Git about the repository. On macOS
  it comes with the Xcode Command Line Tools; on Windows, install
  [Git for Windows](https://git-scm.com/download/win).
- **macOS 11.3 or newer**, because the interface is compiled for a WebKit of
  that age; **Windows 10 or 11**.
- **The Trash path is verified on macOS; the Recycle Bin path is not yet
  verified on Windows.** The Windows release carries the one deletion path that
  has not run on real hardware. `docs/DEV_CONTRACT.md` §7 has it as an open
  item, and `docs/RELEASE.md` has it as a manual check.
- Nothing is uploaded. The only request the app makes is the update check.
