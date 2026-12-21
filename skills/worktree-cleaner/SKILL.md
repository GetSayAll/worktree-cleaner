---
name: worktree-cleaner
description: Audit and safely clean Git worktrees, build artifacts, and repository disk hygiene with the wtc CLI. Use when asked to inspect worktrees, find reclaimable disk space, clean merged worktrees, or remove build output from a repository.
---

# Worktree Cleaner

Use the `wtc` command (Worktree Cleaner CLI). It reads a repository read-only and
explains every item with one of three verdicts: **Safe**, **Review**, or
**Unsafe**. Cleanup is always two separate steps: build a plan, then execute that
exact plan after checking it.

## Before you start

Check that the command exists:

```bash
wtc --version
```

If `wtc` is unavailable, install it from the Worktree Cleaner README (a release
binary, or Settings → "Install CLI" in the desktop app). Do not substitute raw
`rm`, `rm -rf`, or `git worktree remove` commands when the CLI is missing.

Write snapshots and plans to a temporary file outside the repository, such as a
`mktemp` path, so the scan does not dirty the working tree.

## Safety rules

- Scanning is read-only. `wtc scan` never modifies the repository or the files it
  inspects.
- Only **Safe** items are selected by default. **Review** items require an
  explicit user decision. **Unsafe** items must never be deleted.
- Never edit a snapshot or plan JSON by hand to change a verdict, add an Unsafe
  item, remove a blocker, or clear `ack_reasons`.
- Never run `wtc clean` without a fresh `wtc scan` and `wtc plan` from that same
  snapshot. If anything changed in the repository after the scan, scan again.
- Ask the user to confirm the plan before running `wtc clean`, and confirm again
  before adding `--acknowledge` for high-risk plans (untracked files, five or
  more items, more than 10 GB, or any unknown size).
- Build artifacts move to the system Trash and are recoverable until emptied.
  Worktrees are permanently removed through Git's worktree API; their branch refs
  remain. Never replace either path with a raw delete.

## Workflow

### 1. Scan

```bash
snapshot="$(mktemp -t wtc-snapshot.XXXXXX.json)"
wtc scan "/absolute/path/to/repo" --output "$snapshot"
```

`--output` writes the full `ProjectSnapshot` contract to the file and prints a
short summary. Use `--json` instead when you want the JSON on stdout or piped.
Keep `--output` outside the repository when its working tree must stay
untouched.
The snapshot contains every worktree and artifact record, its `safety.status`
(`Safe`, `Review`, `Unsafe`), its reasons with evidence, `clone_retirement`,
`hygiene`, and `warnings`. Read the snapshot file and start with a summary for
the user:

- counts of Safe / Review / Unsafe worktrees and artifacts;
- the sizes recorded for the items and any `warnings`;
- why anything notable is Review or Unsafe (use each reason's `code`, `text`, and
  `evidence`, never just the status).

Useful scan options: `--whitelist <path>` (repeatable), `--activity-days <n>`
(default 3), `--max-depth <n>`, `--per-dir-timeout-ms <ms>`, `--scan-budget-ms <ms>`,
`--untracked-unsafe`. Pass the same `--activity-days`, `--untracked-unsafe`,
`--whitelist` and timeout options to `wtc clean` so its re-check applies the same
rules as the scan.

### 2. Build a plan

All Safe worktrees and Safe artifacts at or above 10 MB (plus any Safe artifact
whose size is unknown) are selected by default:

```bash
plan="$(mktemp -t wtc-plan.XXXXXX.json)"
wtc plan "$snapshot" --output "$plan"
```

Add `--json` to print the plan JSON to stdout instead of the summary.

To narrow the plan to exact items, pass `--select <path>` once per worktree or
artifact path from the snapshot. Do not pass a Review item to `--select` unless
the user explicitly asked for that path. To include small Safe artifacts, pass
`--min-artifact-mb 0`. Pass `--whitelist <path>` again if you used it for the scan.

`wtc plan` refuses to select an Unsafe path. Review the plan with the user before
executing:

- `worktree_removals` (permanent): show each path, branch, `command`, and every
  entry in `untracked_files` when `force` is true;
- `trash_moves` (recoverable): show paths, kinds, sizes, and any
  `bundled_with_worktree` owner;
- `blockers` (whitelisted paths — a plan with blockers will not execute);
- `ack_reasons` (items that require `--acknowledge`).

### 3. Execute only after explicit confirmation

```bash
wtc clean --plan "$plan" --snapshot "$snapshot" --json
```

Add `--acknowledge` only when the user explicitly confirms the listed high-risk
items:

```bash
wtc clean --plan "$plan" --snapshot "$snapshot" --acknowledge --json
```

Execution re-checks every item against the snapshot and the current filesystem.
An item that changed or is no longer Safe is skipped with a reason; one failure
does not stop the rest. Report every `ok`, `skipped`, and `failed` entry, any
`log_error`, and the permanent-versus-Trash outcome to the user.

## Other commands

- `wtc workspace <folder> --json` — list Git repositories below a developer root
  without scanning or deleting them.
- `wtc skill` — print this skill document.
- `wtc --help` — all options and exit codes.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Operation failed (I/O, parse error, a cleanup item failed, or the audit log could not be written) |
| 2 | Invalid arguments, or refused by a safety check (blockers, missing acknowledgement, invalid selection) |
| 3 | Path or file not found |
| 4 | Not a Git repository |
| 5 | Permission denied |
