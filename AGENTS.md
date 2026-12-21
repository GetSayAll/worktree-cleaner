# Worktree Cleaner — Development Rules

## Language

**Everything that ships as open source is written in English**: README, commit
messages, code comments, documentation, identifiers, file names, and user-visible
strings. English is the default and the source locale.

Content that is deliberately kept out of the open-source distribution — local
working notes, private configuration, internal scratch material — may be written
in Chinese. `.workbuddy/` is gitignored and is the only such case today.

User-visible application strings live in the message tables under `src/i18n/`:
`en.ts` is the source locale and every other table is a translation of it, with
**exactly the same keys**. Read them through `src/i18n/index.ts` at render time —
never capture a string in a module-level constant, because the table is rebound
when the language changes. `locale.test.ts` fails if a table's keys differ.

## Project rules

- The UI is built with Vue 3.
- The application host is Tauri 2.
- Git parsing, state evaluation, and artifact scanning live in the pure Rust
  crate `worktree-core`. A new cleanup surface lives in its own module under that
  crate.
- The product covers generated data from development tools and coding agents, not
  only Git worktrees, and its name and promotion stay **Worktree Cleaner**. Every
  surface is separate: its own records, plan, re-check, executor, and tests; it
  never enters `ProjectSnapshot` or another surface's plan.
- Core scanning must not depend on any single agent vendor's or tool's directory
  layout. A surface needs a standard marker, an official cache location, a native
  tool API, or explicit user configuration as evidence.
- Scanning is read-only by default.
- Worktrees are removed through Git's worktree API (gix); never with a raw
  directory delete.
- Artifact directories are removed through the macOS Trash or the Windows Recycle
  Bin. A tool-owned resource that cannot safely move through the Trash may use its
  documented native deletion API only, and the plan must say the action is
  permanent; never use a raw permanent-delete command on a user's directory.
- Every deletion decision must be backed by a verifiable reason.
- macOS and Windows behaviour are verified separately.
- **Every Tauri command that does real work is `async`, and its body runs on
  `spawn_blocking`.** A command without the `async` keyword runs on the main thread,
  which is the one that draws the window: a scan takes over a second (1.16 s for a
  single-worktree project, 1.34 s for five) and an execution removes worktrees and
  moves directories, so either one freezes the UI for its whole duration. The work is
  blocking by nature, so it does not belong on an async worker either.

## Where a change belongs

| A change to… | Belongs in… | Governed by |
|---|---|---|
| a reason code's meaning | `crates/worktree-core/src/reason.rs` and the decision table in `docs/PRODUCT_PLAN.md` §5 | DEV_CONTRACT §6 — the documentation change lands in the same commit |
| a deletion guard | `crates/worktree-core/src/path.rs` | D10, product plan §6.4 |
| the worktree verdict | `crates/worktree-core/src/worktree.rs` | D2, D3 |
| the artifact verdict, or the recognised directory names | `crates/worktree-core/src/artifact.rs` | D7, D8 |
| a new cleanup surface, or a change to one surface's evidence rule | its own module under `crates/worktree-core/src/`, the surface table and priority in `docs/PRODUCT_PLAN.md` §1.1–§1.4, and `src/types.ts` | D34 — separate records, plan, re-check and executor; no surface reads another's records and no vendor layout is assumed |
| executing a plan | `crates/worktree-core/src/cleanup.rs` | D5, D6, D11, D14, D18 |
| the audit log | `crates/worktree-core/src/log.rs` | D15 |
| a disk-hygiene rule, the state it reports, or what it reads | `crates/worktree-core/src/hygiene.rs` **and** the rule table in `docs/DISK_HYGIENE.md`, in both languages | D24 — the audit is advisory and never reaches a deletion decision. The Rust test compiles the policy document in and fails when the rule list drifts |
| a hygiene finding's wording, or the fix line under it | `src/i18n/en.ts` and every other table, under `hygiene.states` keyed by rule; `src/views/HygieneView.vue` renders it | D23, and §3 — a table key may not contain a dot, so `B1.1` is `B11` in the tables and `hygieneRuleKey` is the only mapping |
| a field of a contract type | `crates/worktree-core/src/lib.rs` **and** `src/types.ts` | §3 — `src/architecture.test.ts` fails if they disagree |
| an IPC command | `src-tauri/src/lib.rs`, plus `capabilities/default.json` for its permissions, plus `src/platform.ts` | §2 — the dependency direction is `src/` → IPC → `src-tauri/` → `worktree-core`, never back |
| a user-visible string | `src/i18n/en.ts` **and** every other table under `src/i18n/` | D23 — `locale.test.ts` fails if the key sets differ |
| what a list row shows, page width, or table columns | `src/styles.css`, and the row markup in `src/views/*.vue` (`item-row` for the list pages, `cell-*` for the two tables left) | §7 decisions 5 and 6 — `pnpm test:layout` checks margins, row fit and name wrapping in a real browser |
| what the UI does with scan or execution results | `src/state.ts`, through `src/platform.ts` | §2 — the front end never re-makes a decision (D9) |
| the CLI or the installed command | `crates/worktree-cli/` (and `scripts/stage-cli.mjs` when the sidecar build changes) | product plan §10.7 — `wtc` only adapts `worktree-core`; plan selection mirrors the UI defaults and `clean` runs the core executor |
| the agent skill | `skills/worktree-cleaner/SKILL.md` | product plan §10.7 — one source; `wtc skill`, README, and the Settings copy button all reference it |
| the update path, the release feed, or the updater key | `src/update.ts`, `src-tauri/tauri.conf.json` under `plugins.updater`, and `scripts/release-assets.mjs` | D25 — the update check is the app's only network request, and the manifest is written from the signatures the build produced |
| a distribution channel, or whether a channel checks for updates | `src/channel.ts`, `scripts/build-channel.mjs`, `src/update.ts`, and `docs/DISTRIBUTION.md` | D33 — the channel is baked into the bundle; MAS makes no request, while direct and Microsoft Store keep D25 |
| a Mac App Store build or submission step | `docs/MAS.md`, `scripts/mas-build.sh`, `src/channel.ts`, and `docs/DISTRIBUTION.md` | D33 — the App Store owns installation and updates; every MAS build must carry the `mas` channel |
| a release step, a signing identity, or a manual check | `docs/RELEASE.md` and `.github/workflows/release.yml` | — a release is a draft until a person has installed it |

## The gate

`pnpm lint:rust` runs, in order:

1. `node scripts/stage-cli.mjs --profile debug` — stages the `wtc` sidecar that
   `src-tauri` bundles, because Tauri's build script resolves `externalBin` at
   compile time
2. `cargo fmt --all -- --check`
3. `cargo clippy --workspace --all-targets`

What that fails on is declared in `[workspace.lints]` in the root `Cargo.toml`:

- `clippy::all` and `clippy::pedantic` — **denied**. A new lint at either level fails
  the build.
- the rustc `unused` group — **denied**. A leftover variable or import fails the build
  rather than being scrolled past.
- `unsafe_code` — **denied**. The one exception is the libgit2 configuration
  search-path call in `git2_runner.rs`: it is `unsafe` in the `git2` API and is
  isolated in `configure_libgit2` with its safety argument beside it. Nothing else
  needs it.
- `clippy::nursery` — a **warning**, on purpose. Those lints are explicitly
  experimental and come and go between Clippy releases; a gate that turns red because
  the toolchain moved is a gate people learn to ignore.

Ten `pedantic` lints are `allow`ed individually, each with its reason written beside
it in `Cargo.toml`: `use_self`, `must_use_candidate`, `cast_possible_truncation`,
`cast_sign_loss`, `doc_markdown`, `missing_errors_doc`, `missing_panics_doc`,
`too_many_lines`, `struct_excessive_bools` and `option_if_let_else`. Each is a
judgement about this codebase rather than a way to quiet the gate — read the reason
before adding another.

## Frozen design

- Product design and decision tables: `docs/PRODUCT_PLAN.md`.
- Development constraints and acceptance criteria: `docs/DEV_CONTRACT.md`.
  Implementation must follow that file.
- Visual language, typography, component anatomy, and page recipes:
  `docs/DESIGN.md`. The welcome screen is the reference implementation; every
  page follows the same shell, page header, card, row, and control rules.
- The disk-hygiene policy the audit implements: `docs/DISK_HYGIENE.md`, with
  `DISK_HYGIENE.zh-CN.md` kept in step. Its §8 says what the audit reads for each
  rule and what it cannot see; a rule that cannot be observed from inside one
  repository is reported as `unknown`, never as met.
- Changes touching D1–D24, field contracts, or reason-code semantics require the
  documentation change to land in the same commit.
- UI structure and information architecture follow the frozen design under `src/`.
  The desktop shell reads real scan results over Tauri IPC and writes the audit
  log to disk. `src/mock/` is what the **browser preview** reads, and every page
  that shows it says so; a desktop build never touches it.
- Open items and proposals: `docs/DEV_CONTRACT.md` §7. A proposal is implemented
  only once it is approved there.
