// English message table — the source locale for Worktree Cleaner.
//
// Everything a user can read lives here, grouped by area and nested at most
// three levels deep. Interpolated values are arrow functions rather than
// template placeholders so a translation is free to reorder or drop arguments
// to fit its own grammar.
//
// This file holds user-visible copy only. Scanner-produced reason text and
// evidence are data, not UI chrome, and stay with the scan results in
// src/mock/snapshot.ts.

// Kept as a module constant so the plan blocker banner and the exported plan
// use the same sentence.
const blockerPrefix = "Protected path: ";

export const en = {
  // The words that differ by the machine the app runs on. A string writes
  // `{{trash}}` and `applyLocale` fills it in (see `./index.ts`), so the interface
  // names the one system the reader is on. `other` is a browser preview on a third
  // system: the generic noun rather than a guess.
  platform: {
    trash: { macos: "Trash", windows: "Recycle Bin", other: "system trash" },
    fileManager: { macos: "Finder", windows: "File Explorer", other: "file manager" },
    pathExample: { macos: "/Users/you/repo", windows: "C:\\Users\\you\\repo", other: "/path/to/your-repo" },
  },
  app: {
    name: "Worktree Cleaner",
    tagline: "Safe cleanup for the disk your coding agents leave behind.",
    readOnlyNote:
      "Read-only scan · every deletion is checked again.",
    versionNote: "v{{version}}",
    sampleData: "Sample data",
    previewNote: "Browser preview",
    switchProject: "Switch project",
    noProject: "No project selected",
    pickRepository: "Pick a repository to start scanning",
    desktopOnly:
      "Open the desktop app to do this."
  },
  preview: {
    // Said on the pages that offer an action, because a button that looks available
    // and does nothing is the failure this build was rewritten to remove.
    notice:
      "Browser preview · sample data; cleanup is disabled."
  },
  nav: {
    project: "Project",
    scan: "Scan",
    workspace: "Repositories",
    caches: "System caches",
    buildCaches: "Build caches",
    simulators: "Simulators",
    toolData: "Tool data",
    containers: "Containers",
    virtualMachines: "Virtual machines",
    overview: "Overview",
    worktrees: "Worktree",
    artifacts: "Build artifacts",
    hygiene: "Disk hygiene",
    plan: "Cleanup plan",
    result: "Result",
    history: "History",
    settings: "Settings"
  },
  status: {
    label: {
      Safe: "Safe to delete",
      Review: "Needs review",
      Unsafe: "Must not delete"
    },
    short: {
      Safe: "Safe",
      Review: "Review",
      Unsafe: "Blocked"
    }
  },
  // The rules behind the three verdicts, stated once on the overview and in
  // shortened form where the reader acts on them. The full decision tables live
  // in docs/PRODUCT_PLAN.md section 5; this is the reader-facing summary.
  rules: {
    title: "Cleanup rules",
    shortLabel: "Rule:",
    hint: "Every row follows the same rules; only Safe items are selected by default",
    safeBody:
      "The worktree is clean and its work is in the default branch, or its branch ref is kept and every ignored entry is proven generated, reproducible, or empty; or the artifact is rebuildable or empty, and free of protected content",
    reviewBody:
      "Work is unmerged with ignored content that is not proven disposable, files are untracked, recent activity could still be lost, or a check did not finish",
    unsafeBody: "Main worktree, uncommitted changes, credentials, a lock, tracked files, or the whitelist",
    defaultSelected: "Selected by default",
    defaultUnselected: "Not selected",
    defaultDisabled: "Cannot be selected",
    footer:
      "Worktrees are deleted permanently; their branches remain. Build artifacts go to the {{trash}} and can be restored.",
    worktreesSummary:
      "Only Safe items are selected by default; Review items are grouped by what deletion can lose and are never selected automatically; Unsafe items cannot be selected",
    artifactsSummary:
      "Only rebuildable or empty artifacts are deleted; everything else needs review.",
    welcomeSummary:
      "After a scan, every item is Safe to delete, Needs review, or Must not delete; only Safe items are selected by default",
    planSummary: "Only selected items that still pass the check run."
  },
  // One entry per ReasonCode, in the order `src/types.ts` declares them. The core
  // ships the same codes, so a verdict can be rendered in the reader's language
  // instead of the language of the process that found it. `evidence` is not here:
  // it is a command, a count or a path, and it stays verbatim.
  //
  // `wt.cannot_verify` has four wordings in the core ("cannot read the worktree
  // status", "cannot read the HEAD commit time", "cannot read the merge status",
  // "cannot read {label}"). The conclusion is identical in all four, so one entry
  // covers them and the evidence line below carries the detail.
  reasons: {
    wt: {
      main: "this is the main worktree",
      locked: "locked by Git",
      dirty: "has uncommitted changes",
      unpushed: "has commits that were never pushed",
      // The append-only replacement: the old `unpushed` code was Unsafe and is
      // retained only so audit logs written before the change still render.
      unpushed_branch: "has commits not pushed to the upstream branch",
      detached: "HEAD is detached",
      no_upstream: "has no upstream branch and is not merged",
      unmerged: "not merged into the default branch",
      untracked: "has untracked files",
      credentials: "contains what looks like a credential file",
      reproducible_checkout: "contains a reproducible nested checkout",
      reclaimable_clean:
        "clean; the branch ref is kept and every ignored entry is generated, reproducible, or empty",
      // No longer produced by a scan: a stash belongs to the repository, not to the
      // worktree being judged. Kept so that audit logs written before it was withdrawn
      // still render.
      stash: "has stash entries",
      recent_activity: "committed within the activity window",
      agent_active: "a Git command may be running",
      cannot_verify: "cannot complete the check",
      whitelisted: "matches a whitelist rule",
      prunable: "the working directory no longer exists",
      merged: "merged into the default branch",
      absorbed: "the changes this branch made are already in the default branch",
      // No longer produced: absorption is the content answer, and a difference is
      // `unmerged`. Kept so audit logs written before the change still render.
      absorbed_content_changed:
        "the change is in the default branch, but the files it touched changed afterwards",
      clean: "clean working tree"
    },
    af: {
      git_tracked: "the directory contains files committed to the repository",
      nested_git: "contains a nested Git repository",
      authored_content: "contains hand-written content",
      credentials: "contains what looks like a credential file",
      symlink_outside: "symlink pointing outside the project",
      whitelisted: "protected by a whitelist rule",
      recent_activity: "changed recently",
      cannot_verify: "could not complete the check",
      empty: "the directory is empty",
      git_ignored: "ignored by .gitignore",
      rebuildable: "regenerable directory",
      unknown_cache: "cache owner is not recognised"
    },
    dk: {
      stopped: "the stopped container may hold local data",
      running: "the container is in use"
    },
    sim: {
      rebuildable: "regenerable simulator runtime",
      unavailable: "the simulator item is unavailable",
      internal: "Apple-internal simulator runtime",
      in_use: "the simulator is in use",
      devices_present: "devices still use this runtime",
      device_data: "the device may hold local app state",
      recent_activity: "used within the idle window",
      unknown_age: "last use is unknown",
      whitelisted: "protected by a whitelist rule",
      cannot_verify: "could not complete the check"
    },
    cl: {
      eligible:
        "the main worktree is clean and every linked worktree is Safe; the whole clone can be removed",
      not_ready: "the clone cannot be removed yet: a check is unfinished or the main worktree is missing",
      stash: "the repository has stash entries",
      no_upstream: "the main branch has no upstream; cannot confirm every commit is pushed"
    }
  },
  // What one executed action did, keyed by DetailCode (src/types.ts). The core
  // decides the code and the raw values; the sentence is written here, which is
  // why the detail column follows the language instead of staying English.
  //
  // `{before}` and `{after}` are the two sides of a field that moved, `{reason}`
  // is a reason code that the reason table below also knows. A raw Git or OS
  // error stays in the record's arguments for the log; it is not shown in the
  // reader's sentence. `{field}` is looked up in `fields` and removed before
  // this runs.
  detail: {
    yes: "yes",
    no: "no",
    // Keyed as family/name, not as the dotted code, for the same reason
    // `reasons` is: the test helpers walk a table by splitting a path on dots,
    // so a key that contains one would be read as two segments.
    codes: {
      worktree: {
        not_in_scan: "No longer present; nothing was executed.",
        changed: "changed since the plan was made: {before} → {after}; not deleted",
        no_longer_safe: "no longer safe to delete: {reason}",
        removed: "Removed",
        remnants:
          "Removed, but the directory is still on disk.",
        remove_failed:
          "Could not remove this worktree. It may have uncommitted or untracked files, or be in use.",
        pruned: "Leftover records cleaned up",
        prune_failed:
          "Could not clean up this worktree's Git records. Try again later."
      },
      artifact: {
        not_in_scan: "No longer present; nothing was executed.",
        not_a_known_kind:
          "No longer an artifact directory; not deleted.",
        changed: "changed since the plan was made: {before} → {after}; not deleted",
        no_longer_safe: "no longer safe to delete: {reason}",
        vanished: "this directory is no longer on disk, so there was nothing to delete",
        unmeasurable: "Size could not be measured; not deleted.",
        trashed: "moved to the {{trash}}",
        trash_failed:
          "The directory could not be moved to the {{trash}}. It may be in use, or the account may lack permission."
      },
      prunable: {
        metadata_only:
          "The directory was already gone. Only leftover records were cleaned up; no files were touched."
      },
      precondition: {
        failed: "Path check failed; not deleted."
      },
      bundled: {
        with_worktree: "Removed with its worktree."
      },
      clone: {
        not_ready:
          "The clone was not removed. The main worktree or a linked worktree no longer met the removal conditions.",
        retired: "The whole clone was moved to the {{trash}}.",
        retire_failed:
          "The clone could not be moved to the {{trash}}. Its linked worktrees may already be removed; the main clone is still on disk."
      },
      simulator: {
        not_ready:
          "The simulator item was not removed because its state changed after the plan was made.",
        vanished: "The simulator item no longer exists.",
        deleted: "deleted through simctl; this cannot be undone",
        delete_failed:
          "simctl could not delete this item. It may be in use, or Xcode may need it.",
        still_present:
          "simctl reported success, but the item is still listed. Nothing was confirmed as removed."
      },
      tool_data: {
        not_in_scan: "No longer in the fresh inventory; nothing was moved.",
        changed: "changed since the plan was made; not moved",
        no_longer_safe: "no longer a safe tagged cache: {reason}; not moved",
        trashed: "moved to the {{trash}}",
        trash_failed:
          "The directory could not be moved to the {{trash}}. It may be in use, or the account may lack permission."
      },
      virtual_machine: {
        not_in_scan: "No longer in the fresh inventory; nothing was moved.",
        changed: "changed since the plan was made; not moved",
        trashed: "moved to the {{trash}}",
        trash_failed:
          "The VM item could not be moved to the {{trash}}. It may be in use, or the account may lack permission."
      },
      docker: {
        not_in_scan: "No longer in the fresh Docker inventory; nothing was removed.",
        no_longer_stopped:
          "The container is no longer stopped; Docker did not remove it.",
        removed: "removed with docker rm; this cannot be undone",
        remove_failed:
          "Docker did not remove this container. It may have started, or the daemon refused.",
        still_present:
          "Docker reported success, but the container is still listed. Nothing was confirmed as removed."
      }
    },
    // The name of the field that moved, for the `changed` codes. Without these
    // the sentence would read "size changed … " with the field name in English.
    fields: {
      level: "the verdict",
      prunable: "the working directory",
      dirty: "the uncommitted changes",
      untracked: "the untracked files",
      merged: "the merge status",
      size: "the size",
      files: "the file count",
      tracked: "Git tracking",
      ignored: "the ignore rules",
      symlink: "the symlink"
    },
    legacy: "Older record"
  },
  // What the user did, keyed by ActivityAction. The deletions live in their own
  // section above; these are the other half of "what happened on this machine",
  // and they are the half a reader has no other way to reconstruct.
  activity: {
    codes: {
      scan: {
        started: "Started a scan",
        finished: "Scan finished: {worktrees} worktrees, {artifacts} artifact directories",
        failed: "The scan did not finish. The operation log has the technical detail.",
        cancelled: "Cancelled the scan after {elapsed}"
      },
      workspace: {
        discovered: "Found {repositories} repositories in this folder"
      },
      project: {
        switched: "Switched to this project from {from}"
      },
      plan: {
        generated:
          "Generated a plan: {worktrees} worktrees, {artifacts} artifact directories, {total_bytes} to release",
        exported: "Copied the plan: {item_count} items"
      },
      settings: {
        changed: "Changed a setting"
      },
      cleanup: {
        confirmed:
          "Confirmed the cleanup: {worktrees} worktrees, {artifacts} artifact directories, {forced} with untracked files"
      },
      trash: {
        opened: "Opened {{trash}}"
      }
    },
    kinds: {
      deletion: "Deleted",
      action: "You did"
    },
    filterAction: "Your actions"
  },
  common: {
    unknown: "unknown",
    none: "(none)",
    emDash: "—",
    detached: "(detached)",
    detachedHead: "(detached HEAD)",
    defaultBranch: "default branch",
    unsafeTooltip: "Must not delete items cannot be selected",
    unknownAgent: "unknown agent",
    unknownAgentHint:
      "No agent marker appears in the path or branch. The label is informational and does not affect deletion safety.",
    reveal: "Show in {{fileManager}}",
    revealShort: "↗",
    revealHint: "Show this item in {{fileManager}}",
    mainWorktree: (name: string) => `${name} (main worktree)`,
    showMore: (count: number) => (count === 1 ? "Show 1 more" : `Show ${count} more`),
    showLess: "Show less",
    rescan: "Rescan",
    copied: "Copied",
    action: {
      worktreeRemove: "Remove Worktree",
      trashMove: "Move to {{trash}}",
      prune: "Clean up leftovers",
      cloneRetire: "Remove whole clone",
      simulatorDelete: "Delete simulator item",
      dockerRemove: "Remove Docker container"
    },
    outcome: {
      // Every row on the result page is a deletion, so the label says what happened
      // to the thing rather than naming the run's internal state.
      ok: "Deleted",
      skipped: "Not deleted",
      failed: "Delete failed"
    }
  },
  units: {
    bytes: "B",
    kilobytes: "KB",
    megabytes: "MB",
    gigabytes: "GB",
    terabytes: "TB",
    atLeast: "≥ ",
    seconds: (n: number) => `${n}s`,
    fileCount: (count: string) => `${count} files`
  },
  time: {
    justNow: "just now",
    hoursAgo: (n: number) => `${n} hours ago`,
    oneDayAgo: "1 day ago",
    daysAgo: (n: number) => `${n} days ago`,
    monthsAgo: (n: number) => `${n} months ago`,
    yearsAgo: (n: number) => `${n} years ago`
  },
  scan: {
    title: "Scanning",
    elapsed: (clock: string) => `Elapsed ${clock}`,
    cancel: "Cancel",
    scanning: "scanning…",
    stages: {
      worktrees: {
        label: "Find worktrees",
      },
      status: {
        label: "Check changes",
      },
      artifacts: {
        label: "Find build artifacts",
      },
      cache: {
        label: "Find build caches",
      },
      verify: {
        label: "Summarize",
      }
    }
  },
  errors: {
    noRepositories: (path: string) =>
      `No Git repositories were found under ${path}. Choose a repository, or a folder that contains one.`,
    picker: "The folder picker could not open. Type or paste the project path instead.",
    historyRead: "The local operation log could not be read. Check the log file's permissions.",
    openTrash: "The {{trash}} could not be opened. Open it manually.",
    openLogDirectory: "The log directory could not be opened. Check that the path still exists.",
    clearLog: "The log could not be cleared. Check the file's permissions.",
    reveal: "The item could not be shown. It may have moved or been deleted.",
    execute: "The cleanup did not finish. Try again; if it still fails, read the operation log.",
    logWrite: (path: string) =>
      `The cleanup ran, but the operation log at ${path} could not be written, so the audit trail is incomplete. Check disk space and the log directory's permissions.`,
    scan: {
      empty: "Choose a project folder first.",
      notFound: (path: string) =>
        `This folder could not be found: ${path}. Check the path and try again.`,
      notRepository: (path: string) =>
        `${path} is not a Git repository, and it is not inside one. Choose the project folder that contains .git, or run git init first.`,
      gitUnavailable:
        "Git information could not be read. Check that the folder is accessible. The operation log has the technical detail.",
      unknown:
        "The scan did not finish. Try again; the operation log has the technical detail."
    }
  },
  // Scanner notes are matched by `warningText` in src/format.ts. The raw string
  // stays on the record for logs and for a newer core this build does not know.
  warnings: {
    noWorktrees: (path: string) =>
      `Git reported no worktrees for ${path}; its count is unknown`,
    worktreeCount: (path: string, detail: string) =>
      `the worktree count for ${path} could not be read: ${detail}`,
    discoveryEntries: (count: number) =>
      `workspace discovery stopped after ${count} entries; some repositories may be missing`,
    discoveryRepositories: (count: number) =>
      `workspace discovery stopped after ${count} repositories`,
    discoveryTrash: (path: string) =>
      `${path} is inside the {{trash}}; discovery does not read the {{trash}}`,
    otherClones: (count: number, path: string) =>
      `found ${count} other local clone(s) sharing the selected repository's origin remote under ${path}`,
    noRepositories: (path: string) => `no Git repositories were found below ${path}`,
    stashCount: (detail: string) =>
      `the repository stash count could not be read: ${detail}`,
    scanBudgetWorktrees: (seconds: number, scanned: number, total: number) =>
      `the scan budget of ${seconds}s ran out after ${scanned} of ${total} worktrees; the remaining ones were not scanned`,
    sizeUnknown: (path: string, seconds: number) =>
      `size measurement of ${path} did not complete within ${seconds}s; the size is recorded as unknown`,
    trashedWorktrees: (count: number) =>
      `${count} worktree(s) inside the {{trash}} were not scanned; the {{trash}} is left alone`,
    artifactBudget: (path: string, checked: number) =>
      `the scan budget ran out; artifact scanning stopped at ${path} (${checked} directories checked so far)`,
    vanished: (path: string) =>
      `${path} is no longer on disk; it is reported as unmeasurable rather than empty`,
    cacheRead: (path: string, error: string) =>
      `${path} could not be read while looking for build caches: ${error}`,
    cacheScanLimit: (count: number) =>
      `the build-cache scan stopped after ${count} entries; some caches may be missing`,
    cacheRootMissing: (path: string) =>
      `the build-cache root does not exist or is not a directory: ${path}`,
    noCaches: (path: string) =>
      `no directories carrying CACHEDIR.TAG were found below ${path}`,
    cacheInspect: (path: string, error: string) =>
      `${path} could not be inspected: ${error}`,
    cacheSizeUnknown: (path: string) =>
      `size measurement of ${path} did not complete; the cache is shown as unmeasurable`,
    ignoreCheck: (probe: string, detail: string) =>
      `the ignore check could not answer for ${probe}: ${detail}`,
    hygieneBudget: (slot: string) =>
      `the scan budget ran out; ${slot} and the slots after it were not measured`,
    keepFileUnreadable: (error: string) =>
      `.worktree-keep could not be read, so its exceptions do not apply: ${error}`
  },
  workspace: {
    title: "Repositories",
    lede:
      "This folder contains several Git repositories. Each one is scanned and cleaned on its own, so every worktree verdict stays anchored to its repository's default branch.",
    chooseAnother: "Choose another folder",
    repositoriesTitle: (count: number) => `Repositories (${count})`,
    batchHint: "Scan all, then open a repository to clean it under its own plan",
    scanAll: (count: number) => (count === 1 ? "Scan this repository" : `Scan all ${count} repositories`),
    scanningAll: (completed: number, total: number) =>
      `Scanning ${Math.min(completed + 1, total)} of ${total} repositories…`,
    cancelScanAll: "Cancel scan",
    batchSummary: (done: number, worktrees: number, artifacts: number) =>
      `${done} scanned · ${worktrees} worktrees · ${artifacts} artifact directories`,
    batchFailed: (count: number) =>
      count === 1 ? "1 repository could not be scanned" : `${count} repositories could not be scanned`,
    worktrees: (count: number | null) =>
      count === null
        ? "worktree count unknown"
        : count === 1
          ? "1 worktree"
          : `${count} worktrees`,
    scan: "Scan repository",
    retry: "Retry scan",
    openScan: "Open scan",
    scanningRepository: (name: string) => `Scanning ${name}…`,
    scanSummary: (worktrees: number, artifacts: number, safe: number, review: number, unsafe: number) =>
      `${worktrees} worktrees, ${artifacts} artifact directories · ${safe} safe, ${review} review, ${unsafe} blocked`,
    scanFailed: "This repository could not be scanned. Nothing was changed.",
    rowEvidence: "Read-only discovery; scan this repository to evaluate its worktrees",
    empty: "No Git repositories were found under this folder."
  },
  retire: {
    title: "Remove whole clone",
    lede:
      "Move this whole clone to the {{trash}}. Its linked worktrees are removed through Git first, so their branch refs stay in the clone.",
    requirements:
      "To remove the whole clone, the main worktree must be clean and pushed (no changed, untracked or credential files; the branch has an upstream and no unpushed commits), the repository must have no stash, and every linked worktree must be safe to delete.",
    blockers: "What is blocking removal",
    cloneTitle: "Clone",
    mainWorktree: "Main worktree",
    linkedWorktrees: (count: number) =>
      count === 1
        ? "1 linked worktree will be removed first"
        : `${count} linked worktrees will be removed first`,
    noLinked: "No linked worktrees.",
    eligible: "Can be removed",
    blockedBadge: "Cannot remove yet",
    trashNotice:
      "The whole clone, including .git, moves to the {{trash}} and can be restored until the {{trash}} is emptied. Linked worktree removal is permanent; their branch refs stay in the clone.",
    acknowledge:
      "I understand that the linked worktrees are removed permanently and the clone is moved to the {{trash}}.",
    confirm: "Move whole clone to {{trash}}",
    retiring: "Moving clone to {{trash}}…",
    blocked: "Resolve the blockers above before removing this clone.",
    back: "Back to overview"
  },
  caches: {
    title: "System caches",
    lede:
      "A separate, read-only inventory of known cache roots. Only directories you select are moved to the {{trash}}; no source tree is touched.",
    rulesSummary:
      "Known cache directories are Safe. An unrecognised cache owner is Review and is never selected automatically.",
    scanning: "Scanning caches…",
    rescan: "Rescan caches",
    scanFailed:
      "The cache inventory did not finish. Try again; the operation log has the technical detail.",
    stats: {
      directories: "Cache directories",
      directoriesSub: "Read-only inventory",
      bytes: "Logical cache size",
      bytesSub: "Logical bytes across every listed cache",
      bytesUnknown: (count: number) =>
        count === 1 ? "1 directory could not be measured" : `${count} directories could not be measured`,
      selected: "Selected",
      selectedSub: (bytes: string) => `${bytes} to the {{trash}}`
    },
    inventoryTitle: "Known cache roots",
    inventoryHint: "Showing caches above the artifact size threshold; unknown owners need an explicit choice",
    selectAllKnown: "Select every known-safe cache",
    unknownOwner: "owner unknown",
    files: "files",
    empty: "No cache directories at or above the size threshold were found.",
    planTitle: "Cache cleanup plan",
    planHint: "Every selected path is re-checked before it moves",
    planLede:
      "These directories go to the {{trash}}. Closing the owning app first avoids moving files it is still writing.",
    noSelection: "Select a cache directory to build a plan.",
    planTotal: (bytes: string) => `Selected size: ${bytes}`,
    ackConfirm:
      "I reviewed the selected cache directories. I understand they will move to the {{trash}} and can be restored.",
    execute: "Move selected to {{trash}}",
    running: "Moving…",
    resultTitle: "Cache result",
    openTrash: "Open {{trash}}",
    resultSummary: (moved: number, bytes: string, failed: number) =>
      `Moved ${moved} cache directories to the {{trash}} (${bytes}); ${failed} selected items were not moved.`,
    columns: {
      directory: "Directory",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    history: "View history",
    footer: "Unknown cache owners stay Review even when their size is large.",
    backToProject: "Back to project"
  },
  buildCaches: {
    title: "Build caches",
    lede:
      "When you scan a folder, the app also looks for build roots marked by CACHEDIR.TAG, such as SwiftPM's per-build directories. It checks the project and its nearby parent folders, so you do not need to know where the cache lives or start a second scan; only the roots you select are moved to the {{trash}}.",
    rulesSummary:
      "A tagged build root is a rebuildable cache. Credentials, recent activity, symlinks and whitelist matches still need review or block deletion.",
    scopeTitle: "Cache search scope",
    scopeHint: "The project and a few parent folders are searched automatically; choose another folder only when the cache lives elsewhere.",
    noScope: "No folder has been scanned yet. Choose one to start.",
    chooseFolder: "Choose folder",
    scan: "Scan for build caches",
    scanning: "Scanning build caches…",
    rescan: "Rescan build caches",
    scanFailed:
      "The build-cache inventory did not finish. Try again; the operation log has the technical detail.",
    emptyRoot: "Choose a folder to start.",
    stats: {
      caches: "Build caches",
      cachesSub: "Directories carrying CACHEDIR.TAG",
      bytes: "Logical size",
      bytesSub: "Logical bytes across every listed build root",
      bytesUnknown: (count: number) =>
        count === 1 ? "1 build root could not be measured" : `${count} build roots could not be measured`,
      selected: "Selected",
      selectedSub: (bytes: string) => `${bytes} to the {{trash}}`
    },
    inventoryTitle: "Tagged build roots",
    inventoryHint: "Only directories carrying CACHEDIR.TAG are listed; the artifact size threshold applies",
    selectAllSafe: "Select every safe build cache",
    files: "files",
    empty: "No directories carrying CACHEDIR.TAG were found below this folder.",
    planTitle: "Build-cache cleanup plan",
    planHint: "Every selected path is re-checked before it moves",
    planLede:
      "These build roots go to the {{trash}} and can be restored. Close any build still writing to them first.",
    noSelection: "Select a build root to build a plan.",
    planTotal: (bytes: string) => `Selected size: ${bytes}`,
    ackConfirm:
      "I reviewed the selected build roots. I understand they will move to the {{trash}} and can be restored.",
    execute: "Move selected to {{trash}}",
    running: "Moving…",
    resultTitle: "Build-cache result",
    openTrash: "Open {{trash}}",
    resultSummary: (moved: number, bytes: string, failed: number) =>
      `Moved ${moved} build roots to the {{trash}} (${bytes}); ${failed} selected items were not moved.`,
    columns: {
      directory: "Directory",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    history: "View history",
    footer: "Only tagged build roots are in scope; an untagged directory needs its own reason to be removed.",
    backToProject: "Back to project"
  },
  simulators: {
    title: "Simulators",
    lede:
      "A read-only inventory of CoreSimulator runtimes and devices. Deletion uses simctl and is permanent; only items you select explicitly are removed.",
    unsupported:
      "This build has no simctl inventory. Simulator cleanup is not available here.",
    rulesSummary:
      "A runtime with no devices is Safe only when Apple can download it again. A device is Review only after the idle window because its data can hold local state; a booted, recently used, or unknown-age item is Unsafe.",
    scanning: "Scanning simulators…",
    rescan: "Rescan simulators",
    scanFailed:
      "The simulator inventory did not finish. Try again; the operation log has the technical detail.",
    stats: {
      runtimes: "Runtimes",
      runtimesSub: "Installed simulator runtimes",
      devices: "Devices",
      devicesSub: "Simulator device data sets",
      bytes: "Logical size",
      bytesSub: "Logical bytes from simctl and runtime bundles",
      bytesUnknown: (count: number) =>
        count === 1 ? "1 simulator item could not be measured" : `${count} simulator items could not be measured`,
      selected: "Selected",
      selectedSub: (bytes: string) => `${bytes}; permanent deletion`
    },
    inventoryTitle: "Simulator inventory",
    inventoryHint: "Runtimes and devices are separate rows; a booted item is never selectable",
    empty: "No simulator runtimes or devices were reported.",
    devices: (count: string) => `${count} ${count === "1" ? "device" : "devices"}`,
    runtime: "runtime",
    device: "device",
    booted: "booted",
    shutdown: "shutdown",
    permanentWarning:
      "simctl deletion is permanent. The runtime or device data cannot be restored.",
    planTitle: "Simulator cleanup plan",
    planHint: "Every item is re-read before the command runs",
    planLede:
      "These items will be deleted through simctl. This is a permanent native deletion and cannot be undone.",
    noSelection: "Select a simulator item to build a plan.",
    planTotal: (bytes: string) => `Selected logical size: ${bytes}`,
    ackConfirm:
      "I reviewed the selected simulator items. I understand that simctl deletion is permanent and cannot be restored.",
    execute: "Delete selected with simctl",
    running: "Deleting…",
    resultTitle: "Simulator result",
    resultSummary: (done: number, bytes: string, failed: number) =>
      `Deleted ${done} simulator items (${bytes}); ${failed} selected items were not deleted.`,
    columns: {
      target: "Item",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    history: "View history",
    footer: "Session histories and device app data are not cache records; this page lists only simctl runtimes and devices.",
    backToProject: "Back to project"
  },
  toolData: {
    title: "Tool data",
    lede:
      "An inventory of one development tool's data directory. Only a Safe child with a valid CACHEDIR.TAG can move to the {{trash}}; unknown directories remain read-only.",
    scopeTitle: "Tool directory",
    scopeHint:
      "Choose the directory a coding agent or development tool writes to. This surface never reads above it.",
    noScope: "No folder has been selected yet.",
    chooseFolder: "Choose folder",
    pathPlaceholder: "Absolute path to the tool directory",
    scan: "Inspect folder",
    scanning: "Inspecting tool data…",
    rescan: "Inspect again",
    scanFailed:
      "The tool-data inventory did not finish. Try again; the operation log has the technical detail.",
    rulesSummary:
      "Only a directory carrying a valid CACHEDIR.TAG signature is marked as a cache. Session, transcript, memory, credential, and evidence directories are not listed at all.",
    stats: {
      directories: "Directories",
      directoriesSub: "Immediate children of the selected tool directory",
      bytes: "Logical size",
      bytesSub: "Logical bytes; this is not a promise of physical release",
      bytesUnknown: (count: number) =>
        count === 1 ? "1 directory could not be measured" : `${count} directories could not be measured`,
      excluded: "Not listed",
      excludedSub: (count: number) =>
        count === 1 ? "1 session or evidence directory was omitted" : `${count} session or evidence directories were omitted`
    },
    inventoryTitle: "Tool directories",
    inventoryHint: "Only Safe caches with a valid CACHEDIR.TAG can be selected",
    cacheTag: "valid CACHEDIR.TAG",
    unknown: "not a proven cache",
    files: (count: string) => `${count} files`,
    selectAll: "Select all safe tagged caches",
    planTitle: "Tool-data cleanup plan",
    planHint: "Every selected cache is re-read before it moves",
    planLede: "Selected caches move to the {{trash}} and can be restored until it is emptied.",
    noSelection: "Select a safe tagged cache to build a plan.",
    planTotal: (bytes: string) => `Selected logical size: ${bytes}`,
    planBlockers: {
      notSafe: (path: string) => `The selected tool-data directory is no longer a safe tagged cache: ${path}`
    },
    execute: "Move selected to {{trash}}",
    running: "Moving…",
    resultTitle: "Tool-data result",
    resultSummary: (trashed: number, bytes: string, failed: number) =>
      `Moved ${trashed} tagged caches to the {{trash}} (${bytes}); ${failed} selected items were not moved.`,
    columns: {
      target: "Directory",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    openTrash: "Open {{trash}}",
    empty: "No immediate child directories were found.",
    excludedNotice: (count: number) =>
      count === 1
        ? "1 session or evidence directory was deliberately omitted. It is not a cleanup record."
        : `${count} session or evidence directories were deliberately omitted. They are not cleanup records.`,
    footer:
      "Only a directory with a valid CACHEDIR.TAG is eligible. Session, transcript, memory, credential, and evidence directories are never cleanup records.",
    backToProject: "Back to project"
  },
  containers: {
    title: "Containers",
    lede:
      "Docker's aggregate size report and its individual containers. Only a stopped container can be selected for native removal; images, volumes, and build cache stay read-only here.",
    available: "Docker answered the size report.",
    unavailable:
      "Docker is not available or did not answer. Nothing was changed.",
    scanning: "Reading Docker's size report…",
    rescan: "Read again",
    scanFailed:
      "The container inventory did not finish. Try again; the operation log has the technical detail.",
    rulesSummary:
      "The aggregate report is read-only. A stopped container is Review because its writable layer may hold local data; a running container is Unsafe. docker rm is permanent and requires explicit confirmation.",
    stats: {
      kinds: "Resource kinds",
      kindsSub: "Rows reported by docker system df",
      active: "Active resources",
      activeSub: "Sum of Docker's active counts",
      reclaimable: "Reclaimable rows",
      reclaimableSub: "Rows where Docker reports a reclaimable amount"
    },
    inventoryTitle: "Docker resources",
    inventoryHint: "Docker's aggregate report; container removal is a separate object list below",
    containersTitle: "Docker containers",
    containersHint: "Only stopped containers can be selected; nothing is selected by default",
    selectAll: "Select all stopped containers",
    planTitle: "Docker container cleanup plan",
    planHint: "Every selected container is checked again before docker rm",
    planLede:
      "docker rm removes the container and its writable layer permanently. It cannot be undone.",
    planBlockers: {
      notStopped: (id: string) => `The selected Docker container is not stopped: ${id}`
    },
    noSelection: "Select a stopped container to build a plan.",
    ackConfirm:
      "I reviewed the selected stopped containers. I understand that docker rm is permanent and cannot be restored.",
    execute: "Remove selected with docker rm",
    running: "Removing…",
    resultTitle: "Docker container result",
    resultSummary: (removed: number, failed: number) =>
      `Removed ${removed} containers; ${failed} selected containers were not removed.`,
    containerColumns: {
      target: "Container",
      detail: "Detail",
      result: "Result"
    },
    emptyContainers: "Docker reported no containers.",
    active: "active",
    total: "total",
    columns: {
      kind: "Kind",
      active: "Active",
      count: "Count",
      size: "Size",
      reclaimable: "Reclaimable"
    },
    empty: "Docker reported no resource rows.",
    footer:
      "The aggregate report and image/volume/build-cache rows are read-only. Container removal is limited to stopped containers and is permanent; broader prune remains a separate decision.",
    backToProject: "Back to project"
  },
  virtualMachines: {
    title: "Virtual machines",
    lede:
      "An inventory of VM bundles and disk images under one folder. A VM is never selected by default; an explicitly chosen item can move to the {{trash}} after a re-check.",
    scopeTitle: "VM folder",
    scopeHint:
      "Choose a folder holding VM bundles or disk images. Only immediate children with a recognised extension are listed.",
    noScope: "No folder has been selected yet.",
    chooseFolder: "Choose folder",
    pathPlaceholder: "Absolute path to the VM folder",
    scan: "Inspect folder",
    scanning: "Inspecting virtual machines…",
    rescan: "Inspect again",
    scanFailed:
      "The virtual-machine inventory did not finish. Try again; the operation log has the technical detail.",
    rulesSummary:
      "A VM is not a cache. Recognising an extension only describes the item; the reader must select it and confirm that the machine is shut down before it moves to the {{trash}}.",
    stats: {
      bundles: "VM bundles",
      bundlesSub: "Directories such as .utm, .pvm, and .vmwarevm",
      disks: "Disk images",
      disksSub: "Files such as .qcow2, .vmdk, .vdi, and .iso",
      bytes: "Logical size",
      bytesSub: "Logical bytes; sparse disks and snapshots can release less",
      bytesUnknown: (count: number) =>
        count === 1 ? "1 item could not be measured" : `${count} items could not be measured`
    },
    inventoryTitle: "Virtual machines and disks",
    inventoryHint: "No item is selected by default; every move requires an explicit plan",
    selectAll: "Select all inventoried VM items",
    planTitle: "Virtual-machine cleanup plan",
    planHint: "Every selected item is re-read before it moves",
    planLede:
      "Selected VM bundles and disk images move to the {{trash}}. A running machine can keep open handles, so confirm that every selected machine is shut down first.",
    noSelection: "Select a VM bundle or disk image to build a plan.",
    planTotal: (bytes: string) => `Selected logical size: ${bytes}`,
    planBlockers: {
      notInInventory: (path: string) => `The selected VM item is no longer in the inventory: ${path}`,
      whitelisted: (path: string) => `The selected VM item is protected by the whitelist: ${path}`
    },
    ackConfirm:
      "I confirmed that every selected VM is shut down. I understand that its bundle or disk image moves to the {{trash}} and can be restored until it is emptied.",
    execute: "Move selected to {{trash}}",
    running: "Moving…",
    resultTitle: "Virtual-machine result",
    resultSummary: (trashed: number, bytes: string, failed: number) =>
      `Moved ${trashed} VM items to the {{trash}} (${bytes}); ${failed} selected items were not moved.`,
    columns: {
      target: "Item",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    openTrash: "Open {{trash}}",
    formats: {
      utm: "UTM bundle",
      vmwarevm: "VMware bundle",
      pvm: "Parallels bundle",
      vmbundle: "VM bundle",
      qcow2: "QCOW2 disk",
      vmdk: "VMDK disk",
      vdi: "VDI disk",
      vhdx: "VHDX disk",
      vhd: "VHD disk",
      hdd: "Virtual disk",
      img: "Raw image",
      raw: "Raw disk",
      iso: "ISO image"
    },
    files: (count: string) => `${count} files`,
    selectionRow: "Explicit selection only; no default cleanup",
    empty: "No VM bundles or disk images were found at this level.",
    footer:
      "Selecting a format is not a safety verdict. A selected VM moves to the {{trash}} only after an explicit shutdown confirmation and a fresh metadata check.",
    backToProject: "Back to project"
  },
  welcome: {
    lede:
      "Audit the disk your coding agents leave behind. Start with a repository: every worktree and build artifact is listed, with the evidence for what can be deleted and what must stay.",
    pathPlaceholder: "Absolute path, like {{path}}",
    chooseFolder: "Choose folder",
    chooseFolderTitle: "Open the system folder picker",
    chooseFolderUnavailable: "Type the path instead.",
    startScan: "Start scan",
    dropHint: "Or drop a project folder here.",
    promises: {
      readOnlyTitle: "Read-only scan",
      readOnlyBody:
        "The scan changes nothing.",
      evidenceTitle: "Verifiable reasons",
      evidenceBody:
        "Every verdict says why.",
      trashTitle: "Two deletion paths",
      trashBody:
        "Build artifacts can be restored from the {{trash}}; worktrees are permanent."
    },
    recentTitle: "Recent projects",
    recentHint: "Click to scan",
    lastScan: (when: string) => `Last scan ${when}`,
    neverScanned: "not scanned yet",
    recentEmpty: "No projects yet; pick one to start"
  },
  overview: {
    title: "Overview",
    subtitle: (branch: string) => `default branch ${branch}`,
    viewWorktrees: "View Worktree",
    viewArtifacts: "View build artifacts",
    stats: {
      safeLabel: "Safe to delete",
      safeSub: (bytes: string) => `Total ${bytes} · Safe items are selected by default`,
      // Some Safe items timed out during measurement: their bytes are missing, so
      // the total is a lower bound and the count of unmeasurable items is stated
      // rather than silently dropped. The `bytes` argument already carries the
      // "≥" prefix (formatBytes with approximate), so this text must not repeat it.
      safeSubUnknown: (bytes: string, unknown: number) =>
        `${bytes} total · ${unknown} ${unknown === 1 ? "size" : "sizes"} unknown · Safe items are selected by default`,
      reviewLabel: "Needs review",
      reviewSub: "unproven ignored content / changed recently",
      unsafeLabel: "Must not delete",
      unsafeSub: "main worktree / dirty / locked / committed to the repository",
      reclaimableLabel: "Estimated logical size",
      reclaimableSub: (count: number, worktrees: number, artifacts: number) =>
        `Logical bytes for ${count} selected items · Worktree ${worktrees} · artifacts ${artifacts}`
    },
    warningTitle: "Scan incomplete · ",
    largestWorktrees: "Largest worktrees",
    viewAll: (n: number) => `View all ${n}`,
    mainWorktreeSuffix: " · main worktree",
    largestArtifacts: "Largest build artifacts",
    artifactMeta: (ecosystem: string, files: string) => `${ecosystem} · ${files} files`,
    selected: (n: number) => `Selected ${n} items · Estimated reclaimable`,
    // Under the reclaimable card: an unmeasurable selection makes the figure a
    // lower bound, and the user must be able to see that at a glance.
    selectedUnknown: (n: number) =>
      `${n} selected items have unknown size; the total is a minimum.`,
    selectAllSafe: "Select all Safe items",
    selectHint: "Select items on the Worktree or Build artifacts page; Safe items are selected by default",
    adjustSelection: "Adjust selection",
    generatePlan: "Generate cleanup plan"
  },
  worktrees: {
    title: "Worktree",
    mainWorkspaceBadge: "Main workspace · Protected",
    mainWorkspaceHint: (_branch: string) =>
      "The main workspace is the repository itself and cannot be removed as a worktree; use Remove whole clone to move the whole clone to the {{trash}}.",
    // `git worktree add` takes any path, so a worktree of the repository the user
    // picked can sit anywhere. The page says so rather than leaving the reader to
    // notice that a path is not under the directory at the top of the window.
    outsideRoot: "outside the selected directory",
    outsideRootHint:
      "Outside the selected directory, but still scanned and removable.",
    filterAll: (n: number) => `All ${n}`,
    filterSafe: (n: number) => `Safe to delete ${n}`,
    filterReview: (n: number) => `Needs review ${n}`,
    filterUnsafe: (n: number) => `Must not delete ${n}`,
    searchPlaceholder: "Search by path or branch",
    selectAll: "Select every worktree that can be removed",
    reviewGroupHint: (n: number) =>
      `${n} ${n === 1 ? "worktree needs" : "worktrees need"} review; they are grouped by what deletion can lose.`,
    reviewGroupHintAction: "Review by risk",
    reviewGroupBatchTitle: "No untracked files",
    reviewGroupBatchImpact:
      "Branch refs are kept. No uncommitted or untracked files will be lost; Git-ignored files inside each directory are removed.",
    reviewGroupUntrackedTitle: "Has untracked files",
    reviewGroupUntrackedImpact:
      "Untracked files will be deleted with these worktrees. The cleanup plan lists every file before execution.",
    reviewGroupAttentionTitle: "Needs an individual look",
    reviewGroupAttentionImpact:
      "Recent activity, a detached HEAD, an index lock, or an incomplete check. Select these one by one.",
    reviewGroupCount: (n: number) => `${n} ${n === 1 ? "worktree" : "worktrees"}`,
    reviewGroupSelect: (n: number) => `Select these ${n} ${n === 1 ? "worktree" : "worktrees"}`,
    reviewGroupClear: "Clear this group",
    reviewGroupIndividual: "Select individually",
    details: "Details",
    collapse: "Collapse",
    gitFacts: "Git facts",
    facts: {
      fullPath: "Full path",
      head: "HEAD",
      upstream: "Upstream",
      mergeStatus: "Merge status",
      stash: "Repository stash",
      untrackedFiles: "Untracked files",
      directorySize: "Directory size"
    },
    stashEntries: (n: number) => `${n} entries`,
    prunableBanner:
      "The working directory is gone; only leftover records are cleaned up, and no files are touched.",
    untrackedLabel: "Untracked files (deleted with this worktree)",
    empty: "No worktrees match the current filters",
    upstreamGone: "working directory is gone",
    upstreamNone: "no upstream branch",
    upstreamCounts: (ahead: number, behind: number) => `upstream ahead ${ahead} / behind ${behind}`,
    mergeMain: "main worktree",
    mergeUnknown: (branch: string) => `cannot be determined whether merged into ${branch}`,
    mergeYes: (branch: string) => `merged into ${branch}`,
    mergeNo: (branch: string) => `not merged into ${branch}`,
    /** The ancestry answer is "no", but every commit's patch is already there. */
    mergeAbsorbed: (branch: string) =>
      `its changes are already in ${branch}`,
    stateGone: "directory is gone",
    stateDirty: (n: number) => `dirty ${n}`,
    stateClean: "clean",
    stateUntracked: (n: number) => `untracked ${n}`,
    stateLocked: "locked",
    selectedSummary: (worktrees: number, artifacts: number) =>
      `Selected ${worktrees} worktrees · ${artifacts} artifacts · Estimated reclaimable`,
    continueToArtifacts: "Continue to artifacts",
    generatePlan: "Generate cleanup plan",
    // Shown on this page because this is where a cleanup starts: a repository that
    // violates the disk-hygiene policy will refill with worktrees and caches after
    // every pass, so the cause has to sit next to the symptom.
    hygieneTitle: "This repository will keep refilling",
    hygieneBody: (n: number) =>
      `${n} disk-hygiene ${n === 1 ? "rule is" : "rules are"} broken; this repository will refill after cleanup.`,
    hygieneAction: "Open disk hygiene"
  },
  artifacts: {
    title: "Build artifacts",
    bySize: "By size",
    byLastActivity: "By last activity",
    showOnlyLargerThan: "Show only larger than",
    summary: (total: number, safe: number, review: number, blocked: number) =>
      `${total} total · Safe ${safe} · Review ${review} · Blocked ${blocked}`,
    groupMeta: (items: number, bytes: string) => `${items} items · ${bytes}`,
    selectAllSafe: "Select all safe items",
    bundledTitle: "Removed together with its owning worktree",
    bundledBadge: "Removed with worktree",
    unowned: "(not owned by any worktree)",
    worktreeSuffix: (name: string) => `${name} (worktree)`,
    fileCountUnknown: "file count unknown",
    symlink: (target: string) => ` · symlink → ${target}`,
    gitTracked: "tracked",
    gitIgnored: "ignored",
    gitUnverified: "unknown",
    gitUntracked: "untracked",
    // The rows name their own fields, so there is no column header to label.
    // This prefix is what stands in for it: "Git ignored" rather than "ignored".
    gitLabel: "Git",
    empty: "No artifact directories are larger than the current minimum",
    selectedSummary: (artifacts: number, worktrees: number) =>
      `Selected ${artifacts} artifacts · ${worktrees} worktrees · Estimated reclaimable`,
    backToWorktrees: "Back to Worktree",
    generatePlan: "Generate cleanup plan"
  },
  // The disk-hygiene policy, as a checklist. One entry per rule of
  // docs/DISK_HYGIENE.md, one per situation the audit can report, and the wiring
  // that makes each rule true. The numbers in `states` arrive as arguments: the
  // audit sends what it measured and the sentence is written here, so a threshold
  // is stated in the reader's language rather than frozen in the scanner.
  hygiene: {
    title: "Disk hygiene",
    lede:
      "Read-only audit; nothing is deleted.",
    metOf: (met: number, total: number) => `${met} of ${total} rules met`,
    stats: {
      violation: "Rules broken",
      advisory: "Worth fixing",
      unchecked: "Not checked",
      met: "Rules met"
    },
    violationBanner: (rules: number) =>
      `${rules === 1 ? "One rule is" : `${rules} rules are`} broken; each finding names its path and fix.`,
    level: {
      ok: "Met",
      advisory: "Worth fixing",
      violation: "Broken",
      unknown: "Not checked"
    },
    rules: {
      L1: "Worktrees live inside the repository",
      L2: "One clone per repository",
      L3: "No nesting",
      L4: "Naming: repo-branch-YYYYMMDD",
      L5: "Ignore entries are anchored and committed",
      L6: "git clean -x and -X are forbidden",
      L7: "Excluded from editor and platform indexes",
      T1: "At most 50 worktrees",
      T2: "A merge closes its worktree",
      T3: "Seven idle days make a worktree stale",
      T4: "Nothing survives 30 days",
      T5: "A session cleans up what it created",
      B1: "Output lives in declared locations only",
      B11: "git status lists no generated path",
      B2: "One cache root, mirrored by worktree name",
      B3: "Shared reads, isolated writes",
      B4: "Disposable by construction",
      B5: "Ten gigabytes per cache slot",
      Q1: "Free space above 15%, frozen below 10%",
      Q2: "The cache stays under a tenth of the volume",
      Q3: "Refused at creation, not reported afterwards",
      X1: "Exceptions carry a rule and an expiry"
    },
    states: {
      L1: {
        outside_repository:
          "Outside {expected}; a worktree beside the repository is not removed when the repository is",
        inside_but_undeclared:
          "Inside the repository but not under {expected}, so Git sees it as ordinary untracked files",
      },
      L2: {
        not_checkable: "Cannot be checked from this repository.",
      },
      L3: {
        nested_worktree: "This worktree sits inside {parent}",
      },
      L4: {
        not_a_slug: "{name} is not lowercase and hyphen-separated",
        too_long: "{name} is {length} characters; the limit is {limit}",
        no_date_suffix: "{name} does not end with its creation date as YYYYMMDD",
        invalid_date: "{name} ends with a date that does not exist",
        missing_repo_prefix:
          "{name} does not start with {prefix}-, so it cannot be traced back to this repository",
      },
      L5: {
        missing_entry: "Nothing ignores the declared paths; {entry} is not in .gitignore",
        no_worktrees_yet:
          "{entry} is not ignored yet; there is no worktree today; the entry is needed before the first one",
        unanchored_pattern:
          "The pattern {pattern} at {source}:{line} has no leading slash, so it matches at any depth — a build inside a worktree quietly creates its own copy",
        local_only:
          "{pattern} lives only in {source}, which is not committed: nobody else's clone ignores either path",
        elsewhere:
          "The paths are ignored by {source}, which is outside this repository's own .gitignore",
        nested_worktree_dir:
          "A .worktree/ directory exists inside a worktree; only the repository root should have one",
      },
      L6: {
        not_checkable:
          "Cannot be checked from this repository.",
      },
      L7: {
        not_checkable:
          "Cannot be checked from this repository.",
      },
      T1: {
        over_cap: "{count} worktrees are registered; the cap is {cap}",
        near_cap: "{count} of {cap} registered; remove one before creating the next",
      },
      T2: {
        merged_still_present:
          "{branch} is already merged into the default branch; removing the worktree is part of finishing the change, not a separate task",
      },
      T3: {
        stale: "No commit and no uncommitted change for {days} days",
        stale_with_changes:
          "No commit for {days} days, and {dirty} changed with {untracked} untracked; reported, not removed: the work has to leave first",
      },
      T4: {
        past_ceiling: "Created {days} days ago; nothing survives {ceiling} days",
        age_unknown:
          "{count} worktrees have no creation time.",
      },
      T5: {
        not_checkable: "Cannot be checked from this repository.",
      },
      B1: {
        outside_declared:
          "This {kind} directory is outside build-cache/, so it cannot be audited, quotaed, or deleted from one place",
      },
      B11: {
        untracked_in_status: "git status lists this {kind} directory as untracked",
        tracked_in_git: "Git tracks files inside this {kind} directory",
      },
      B2: {
        no_cache_root:
          "There is no build-cache/ at the repository root, so every build writes wherever its tool defaults to",
        orphan_slot: "build-cache/{slot} has no worktree named {slot}",
        missing_slots: "{count} worktrees have no cache slot yet: {slots}",
        nested_cache_root: "A second build-cache/ exists inside a worktree",
      },
      B3: {
        not_checkable:
          "Cannot be checked from this repository.",
      },
      B4: {
        not_checkable:
          "Cannot be checked from this repository.",
      },
      B5: {
        slot_over_cap: "This slot holds {size}; the ceiling for one worktree is {cap_bytes}",
        slot_unmeasurable: "The slot size could not be measured.",
      },
      Q1: {
        frozen:
          "{percent} free ({available} of {total}); below 10% nothing new is created — no worktree, cache entry, or release artifact — until free space is back above 12%",
        warning: "{percent} free ({available} of {total}); between 10% and 15% this is a warning",
        space_unknown: "The volume's free space could not be read",
      },
      Q2: {
        over_share: "build-cache holds {size}, {percent} of the volume; the guide is a tenth",
        share_unknown:
          "{count} cache slots could not be measured; the share is a minimum.",
      },
      Q3: {
        not_checkable:
          "Cannot be checked from this repository.",
      },
      X1: {
        entry_without_expiry:
          "Line {line} names a path without a rule and an expiry date, so as written it waives nothing",
        expiry_not_a_date:
          "Line {line} gives {expires} as the expiry; it has to read YYYY-MM-DD",
        expired: "The waiver on line {line} expired on {expires}",
        dangling: "Line {line} waives a path that no longer exists"
      }
    },
    fixes: {
      L1: "Move it in: git worktree move <path> <repo>/.worktree/<repo>-<branch>-<YYYYMMDD>",
      L2: "Keep the canonical clone and make the other a worktree of it",
      L3: "Remove the inner worktree; a worktree never owns another one",
      L4: "Rename it with git worktree move, so the directory carries the branch and the date",
      L5: "Add both entries to .gitignore, anchored, and commit them",
      L6: "Install the shell wrapper below; it is the only hard gate this rule can have",
      L7: "Add both paths to the editor's search exclusions and the platform index's ignore list",
      T1: "Remove a worktree before creating the next one",
      T2: "git worktree remove -- <path>, then delete build-cache/<name>/",
      T3: "Remove it — or push the branch first if it holds work",
      T4: "Push the branch or export a patch, then remove it; the ceiling is not negotiable",
      T5: "Remove it before the session ends, or hand it over by naming it and the next action",
      B1: "Point the build at its slot through WORKTREE_BUILD_CACHE, then delete this directory",
      B11: "Ignore it, or move it under build-cache/ and ignore it there",
      B2: "Create the slot the worktree writes to, or delete the slot nothing owns",
      B3: "Share resolved dependencies from build-cache/shared/ and keep compiled output per worktree",
      B4: "Make sure nothing reads the slot as an input; then it can be deleted at any time",
      B5: "Clear the slot; a cache may be deleted at any time without warning (B4)",
      Q1: "Free space before creating anything else",
      Q2: "Evict an idle worktree's slot before creating a new one",
      Q3: "Check T1, Q1, and Q2 before creating anything",
      X1: "Write the rule and the expiry date on the line, or delete the line"
    },
    findings: {
      title: "Findings",
      empty: "Every rule this scan can check is met",
      evidence: "Evidence",
      fix: "Fix",
      acceptedTitle: "Accepted exceptions",
      acceptedUntil: (date: string) =>
        `Accepted until ${date}`
    },
    setup: {
      title: "Set up before the first worktree",
      note:
        "The snippets below can be pasted as they are.",
      items: {
        ignore: "Both ignore entries, anchored and committed",
        cache: "One cache root, and the variable that points builds at it",
        guard: "A shell wrapper that refuses git clean -x and -X",
        close: "One command that closes a worktree together with its slot"
      }
    },
    snippets: {
      gitignore: "/.worktree/\n/build-cache/\n",
      cache:
        "export WORKTREE_BUILD_CACHE=\"$PWD/build-cache/<worktree-name>\"\nexport CARGO_TARGET_DIR=\"$WORKTREE_BUILD_CACHE/target\"\n",
      guard:
        "git() {\n  local arg wants_clean=0\n  for arg in \"$@\"; do\n    [ \"$arg\" = clean ] && wants_clean=1\n  done\n  if [ \"$wants_clean\" = 1 ]; then\n    for arg in \"$@\"; do\n      case \"$arg\" in\n        -*x*|*-*X*|--ignored*)\n          printf 'refused: git clean %s would delete .worktree/ (L6)\\n' \"$arg\" >&2\n          return 1 ;;\n      esac\n    done\n  fi\n  command git \"$@\"\n}\n",
      close:
        "git worktree remove -- \"<repo>/.worktree/<name>\"\n# then move build-cache/<name>/ to the {{trash}}\n"
    },
    copy: "Copy",
    scope: {
      title: "What this audit cannot see",
      note:
        "These rules depend on information outside this repository, so they are reported as not checked."
    },
  },
  plan: {
    title: "Cleanup plan",
    lede: "Review before running. Nothing has changed yet.",
    backToAdjustSelection: "Back to adjust selection",
    stats: {
      removeWorktree: "Remove Worktree",
      removeWorktreeSub: "Permanent",
      moveToTrash: "Move to {{trash}}",
      moveToTrashSub: (bundled: number) =>
        `plus ${bundled} ${bundled === 1 ? "item" : "items"} deleted with their worktree (not recoverable)`,
      reclaimable: "Estimated reclaimable",
      reclaimableSub: "Logical file sizes measured at scan time.",
      // The total omits items whose size could not be measured, so it is a lower
      // bound; the count keeps that visible instead of implying an exact figure.
      reclaimableSubUnknown: (n: number) =>
        `${n} ${n === 1 ? "item has" : "items have"} unknown size; the total is a minimum.`,
      autoExcluded: "Auto-excluded",
      autoExcludedSub: "Must-not-delete items never enter the plan."
    },
    blockerPrefix,
    blocker: (path: string) => `${blockerPrefix}${path}`,
    blockerTitle: "Blocked · ",
    ack: {
      force: (n: number) =>
        `Includes ${n} ${n === 1 ? "worktree" : "worktrees"} with untracked files; those files will be deleted too.`,
      // The count threshold is enforced in state.ts; the copy only states the
      // size of the run. The size limit arrives already formatted, so the unit
      // follows the active language.
      count: (n: number) =>
        `This run will process ${n} ${n === 1 ? "item" : "items"}.`,
      size: (limit: string) => `A single run can reclaim more than ${limit}`,
      // With unmeasurable items in the plan the total is a lower bound, so the
      // size threshold above cannot be evaluated: this reason gates the run on
      // its own instead of guessing.
      unmeasurable: (n: number) =>
        `Includes ${n} ${n === 1 ? "item" : "items"} of unknown size; the total is a minimum.`
    },
    checks: {
      title: "Pre-run checks",
      note: "A dash means the check runs again before deletion.",
      recheckNotice:
        "Items are checked again before deletion; changed items are skipped.",
      pathCheck: (n: number) =>
        `Paths checked (${n} ${n === 1 ? "item" : "items"})`,
      whitelistPassed: "Protection check passed",
      whitelistBlocked: (n: number) =>
        `${n} ${n === 1 ? "item" : "items"} protected and excluded`,
      duplicateCheck: (n: number) =>
        `Artifacts removed with a worktree are counted once (${n} ${n === 1 ? "item" : "items"}).`,
      // The two deferred checks say what will be verified before deletion, so a
      // selected item is not mistaken for a guaranteed deletion.
      identityNotRun: "Re-check path and size before deletion.",
      activityNotRun: "Check for new changes before deletion."
    },
    removalGroups: {
      safe: "Safe worktrees",
      batch: "No untracked files",
      untracked: "Has untracked files",
      attention: "Needs an individual look",
      meta: (n: number, bytes: string) =>
        `${n} ${n === 1 ? "worktree" : "worktrees"} · ${bytes}`,
      impact: {
        safe: "All checks passed; these were selected by default.",
        batch:
          "Branch refs are kept; no uncommitted or untracked files will be lost. Git-ignored files inside these directories are removed.",
        untracked:
          "Untracked files will be deleted with these worktrees; every file is listed below before the run.",
        attention:
          "Recent activity, a detached HEAD, an index lock, or an incomplete check. Inspect each path before running."
      },
      showPaths: (n: number) => `Show ${n} paths`,
      hidePaths: "Hide paths"
    },
    channelA: "Remove worktrees permanently",
    items: (n: number) => `${n} ${n === 1 ? "item" : "items"}`,
    noWorktrees: "No worktrees selected",
    needForce: "Has untracked files",
    reviewItem: "Needs review",
    removable: "Removable directly",
    forceNote: (n: number) =>
      `These ${n} untracked files will be deleted too and cannot be recovered:`,
    prunableNote:
      "The working directory is gone; only leftover records are cleaned up, and no files are touched.",
    cleanNote: "The working tree is clean; no unsaved content will be lost",
    channelB: "Move artifact directories to the {{trash}}",
    channelC: "Move build caches to the {{trash}}",
    buildCacheHeader: (n: number, bytes: string) => `${n} ${n === 1 ? "cache" : "caches"} · ${bytes}`,
    buildCacheNote:
      "These tagged build roots sit outside the repository. They can be restored from the {{trash}}; adjust the selection on the Build caches page.",
    buildCacheScanning:
      "Build caches are still being found; the run stays disabled until that scan finishes.",
    trashHeader: (n: number, bytes: string) => `${n} ${n === 1 ? "item" : "items"} · ${bytes}`,
    columns: {
      directory: "Directory",
      files: "Files",
      size: "Size",
      recoverability: "Recoverability"
    },
    removedWithWorktree: "Deleted with worktree (not recoverable)",
    recoverable: "Recoverable from {{trash}}",
    noArtifacts: "No artifact directories selected",
    confirmationTitle: "Confirmation before execution",
    confirmationIntro:
      "This cleanup needs your confirmation:",
    permanenceNote:
      "Worktrees cannot be recovered from the {{trash}}; build artifacts and build caches can.",
    ackConfirm: (n: number) =>
      n > 0
        ? `I reviewed the list, including the untracked files that will be deleted in ${n} ${n === 1 ? "worktree" : "worktrees"} and the selected build caches. I understand that worktree removal is permanent.`
        : "I reviewed the list, including the selected build caches. I understand that worktree removal is permanent.",
    confirmRequired: "Required confirmation",
    confirmed: "Checked",
    confirmHint: "Check this box to enable cleanup",
    confirmRules:
      "Worktrees are deleted permanently and their branches remain. Build artifacts and build caches go to the {{trash}} and can be restored.",
    typeNameBefore: "Type the project directory name",
    typeNameAfter: "to proceed",
    exportTitle: "Plan",
    copy: "Copy",
    hideExport: "Hide export",
    exportPlan: "Copy plan",
    excludedNote: (n: number) =>
      `${n} must-not-delete items were auto-excluded; return to the list to see why`,
    backToAdjust: "Back to adjust",
    runCleanup: "Run cleanup",
    running: "Running…",
    runningNote:
      "Keep the app open.",
  },
  result: {
    title: "Result",
    successTitle: "Cleanup complete",
    successSummary: (worktrees: number, freed: string, artifacts: number, trash: string, clones: number) =>
      `Removed ${worktrees} worktrees; the measured logical size is ${freed}. Moved ${artifacts} artifact directories to the {{trash}}; emptying it can release up to ${trash} logical bytes.${clones > 0 ? ` ${clones} ${clones === 1 ? "whole clone is" : "whole clones are"} in the {{trash}}.` : ""}`,
    partialTitle: "Cleanup finished with skipped items",
    partialSummary: (
      worktrees: number,
      freed: string,
      artifacts: number,
      trash: string,
      failed: number
    ) =>
      `Removed ${worktrees} worktrees; the measured logical size is ${freed}. Moved ${artifacts} artifact directories to the {{trash}}; emptying it can release up to ${trash} logical bytes. ${failed} selected items were not deleted; the table below says why.`,
    totalAfterEmptying: (size: string) =>
      `Logical total after emptying the {{trash}}: ${size}`,
    logicalNote:
      "Sizes are logical file bytes. APFS clone copies, hard links, compression, and deduplication can make the space actually released smaller.",
    topRemaining: "Largest items not deleted",
    topHandled: "Largest items handled",
    openTrash: "Open {{trash}}",
    trashNotice:
      "Build artifacts can be restored from the {{trash}}; worktrees cannot.",
    noTrashNotice:
      "Nothing went to the {{trash}}; the table below says why.",
    worktreePermanentNotice: (n: number) =>
      `${n} ${n === 1 ? "worktree was" : "worktrees were"} permanently deleted. ${n === 1 ? "Its branch remains; its working directory and untracked files do not." : "Their branches remain; their working directories and untracked files do not."}`,
    cloneRetiredNotice: (n: number) =>
      n === 1
        ? "The whole clone was moved to the {{trash}}; restore it there before emptying the {{trash}}."
        : `${n} whole clones were moved to the {{trash}}; restore them there before emptying the {{trash}}.`,
    openLog: "Open log",
    logFailedTitle: "The operation log could not be written",
    stats: {
      freedNow: "Removed (logical)",
      freedNowSub: "worktrees permanently removed; actual free space may be lower",
      freedNowSubUnknown: (n: number) =>
        `At least the measured logical sizes · ${n} worktrees had no measurable size`,
      inTrash: "In {{trash}}",
      inTrashSub: (n: number) =>
        n === 1 ? "1 artifact directory; logical bytes after emptying" : `${n} artifact directories; logical bytes after emptying`,
      inTrashSubUnknown: (n: number) =>
        `At least the measured logical sizes · ${n} artifact directories had no measurable size`,
      handled: "Handled",
      handledSub: (worktrees: number, artifacts: number, clones: number) =>
        `${worktrees} worktrees and ${artifacts} artifact directories${clones > 0 ? `, and ${clones} ${clones === 1 ? "clone" : "clones"}` : ""}`,
      skippedFailed: "Not deleted",
      skippedFailedSub: "nothing was removed; the table below says why"
    },
    perItemTitle: "Per-item results",
    columns: {
      action: "Action",
      target: "Target",
      detail: "Detail",
      result: "Result",
      size: "Size"
    },
    empty: "No execution records",
    footer:
      "Failed items do not affect the others.",
    complete: "Cleanup complete; rescan to confirm the result",
    viewHistory: "View history",
    backToOverview: "Back to overview"
  },
  history: {
    title: "History",
    lede: "Logs are stored locally and never uploaded; see Settings for the location",
    copyLog: "Copy log",
    filterAll: (n: number) => `All ${n}`,
    filterWorktreeRemove: "Remove Worktree",
    filterTrashMove: "Move to {{trash}}",
    empty: "No records",
    reason: {
      confirmed: "Executed after user confirmation",
      rebuildable: "Rebuildable artifact",
      metadata: "Leftover records cleaned up"
    }
  },
  settings: {
    title: "Settings",
    scanScopeTitle: "Scan scope",
    extraScanPaths: "Extra scan paths",
    extraScanPathsHint:
      "One per line; use absolute paths, like {{path}}",
    maxDepth: "Maximum scan depth",
    maxDepthHint: "Deeper scans take longer.",
    perDirTimeout: "Time limit per directory",
    perDirTimeoutHint:
      "A directory that exceeds it is shown with an unknown size; 300 seconds suits large worktrees.",
    totalBudget: "Total scan time limit",
    totalBudgetHint: "Stops at the limit; unscanned items need review.",
    thresholdsTitle: "Criteria",
    activityWindow: "Quiet period (days)",
    activityWindowHint:
      "Items changed within this period need review.",
    artifactThreshold: "Minimum artifact size",
    artifactThresholdHint: "Smaller artifacts are hidden.",
    untrackedUnsafe: "Treat untracked files as unsafe",
    untrackedUnsafeHint:
      "When enabled, a worktree containing untracked files is marked Must not delete",
    protectionTitle: "Protection rules",
    whitelistPaths: "Whitelist paths",
    whitelistPathsHint: "Matching directories are never deleted.",
    protectedBranches: "Protected branches",
    protectedBranchesHint:
      "Comma-separated; the default branch is added automatically.",
    deletionTitle: "Deletion method",
    directoryDeletion: "Artifact directory deletion",
    directoryDeletionHint:
      "Artifact directories always go to the {{trash}}.",
    directoryDeletionOption: "{{trash}}",
    worktreeDeletion: "Worktree deletion",
    worktreeDeletionHint:
      "Deletes the working directory permanently and keeps the branch.",
    worktreeDeletionOption: "Permanent delete",
    strongProtection: "Strong protection",
    strongProtectionHint:
      "Type the project directory name before cleanup.",
    logsTitle: "Logs, language and appearance",
    operationLog: "Operation log",
    operationLogHint: (n: number) => `Written locally and never uploaded; ${n} records so far`,
    operationLogUnknown: "No log folder on this platform.",
    openDirectory: "Open directory",
    clearLog: "Clear log",
    clearLogTitle: "Empty the log file; the file itself stays",
    language: "Language",
    languageHint: "Follows the system by default and can be pinned to one language",
    locale: {
      system: "Follow system",
      en: "English",
      zhCN: "简体中文"
    },
    appearance: "Appearance",
    appearanceHint:
      '"Follow system" follows the light and dark modes of the operating system',
    system: "System",
    light: "Light",
    dark: "Dark",
    pathAbbrevBefore: "Paths are shown using abbreviations like",
    pathAbbrevAfter: "; the full absolute path is written out",
    cliTitle: "CLI and agent skill",
    cliCommand: "Command-line tool",
    cliCommandHint:
      "Installs the wtc command for coding agents from the CLI bundled with this app.",
    installCli: "Install CLI",
    installingCli: "Installing…",
    cliInstalled: (path: string) => `Installed at ${path}`,
    cliInstalledNotOnPath: (path: string, directory: string) =>
      `Installed at ${path}. If wtc is not found in a terminal, add ${directory} to your PATH.`,
    cliInstallConflict: (path: string) =>
      `${path} already exists and was not installed by Worktree Cleaner.`,
    cliBundleMissing:
      "The bundled CLI was missing or not executable next to the app. This build may be incomplete.",
    cliInstallNoHome: "The home folder could not be determined.",
    cliInstallFailed:
      "The CLI could not be installed. Check permissions for the destination folder.",
    cliInstallUnavailable: "The App Store build cannot install a command-line tool.",
    agentSkill: "Agent skill",
    agentSkillHint:
      "SKILL.md teaches coding agents to scan first, review the plan, and clean only what they confirm.",
    copySkill: "Copy skill",
    skillCopied: "Skill copied to the clipboard.",
    skillCopyFailed: "The skill could not be copied to the clipboard."
  },
  update: {
    title: "Updates",
    status: "Status",
    currentVersion: "Installed version",
    hint: "The app checks for a newer version when it starts; the request carries nothing about you or your files",
    storeHint:
      "The Microsoft Store installs updates for this build; the app does not contact the release feed",
    masHint:
      "The App Store installs updates for this build; the app does not contact the release feed",
    managed: "Updates are delivered by the store",
    check: "Check for updates",
    checking: "Checking for updates…",
    upToDate: "This is the latest version",
    available: (version: string) => `Version ${version} is available`,
    download: "Download and install",
    downloading: (percent: number) => `Downloading… ${percent}%`,
    downloadingUnknown: "Downloading…",
    ready: (version: string) => `Version ${version} is installed; restart to run it`,
    readyWindows:
      "The new version is installed; the installer closed the app; open it again to run it",
    restart: "Restart now",
    failed: (message: string) => `The check failed: ${message}`,
    installFailed: (message: string) => `The installation failed: ${message}`,
    banner: (version: string) => `Update ${version} available`,
    desktopOnly: "Only the desktop app checks for updates"
  }
};
