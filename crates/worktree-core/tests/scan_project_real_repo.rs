//! End-to-end scans against a real Git repository.
//!
//! `src/artifact.rs` and `src/worktree.rs` pin the decision tables against
//! canned Git output. This file proves the orchestration matches what real Git
//! answers: the `git ls-files` / `check-ignore` / `status` calls carry absolute
//! paths, the walk starts at each worktree root (D8), and a scan changes nothing
//! (D1).

mod common;

use std::path::Path;

use common::{backdate_tree, Repo};
use worktree_core::reason::ReasonCode;
use worktree_core::{
    scan_project, ArtifactRecord, ProjectSnapshot, SafetyStatus, ScanError, ScanOptions,
};

fn options() -> ScanOptions {
    ScanOptions {
        recent_activity_days: 7,
        ..ScanOptions::default()
    }
}

/// A repository whose main worktree and linked worktree each hold the same
/// layout: an ignored `node_modules`, plus one `dist/` that Git tracks.
///
/// The two `dist/` directories are the D7 pair — identical names, opposite
/// verdicts — and the two `node_modules` are the D8 check: one scan run must
/// treat each worktree as its own project root.
fn build_repo(name: &str) -> Repo {
    let repo = Repo::new(name);
    std::fs::write(repo.root.join(".gitignore"), "node_modules/\ndist/\n")
        .expect("write .gitignore");
    std::fs::write(repo.root.join("package.json"), "{}\n").expect("write manifest");
    std::fs::write(repo.root.join("src.js"), "console.log(1);\n").expect("write source");

    // Ignored build output.
    std::fs::create_dir_all(repo.root.join("node_modules/left-pad")).expect("create node_modules");
    std::fs::write(
        repo.root.join("node_modules/left-pad/index.js"),
        "module.exports = 1;\n",
    )
    .expect("write module");

    // A `dist/` with the same name that Git tracks: `-f` overrides the ignore
    // rule above, which is exactly the situation D7 warns about.
    std::fs::create_dir_all(repo.root.join("dist")).expect("create dist");
    std::fs::write(repo.root.join("dist/generated.js"), "// generated\n").expect("write dist file");
    repo.git(&["add", "-f", "dist/generated.js"]);

    repo.git(&["add", ".gitignore", "package.json", "src.js"]);
    repo.git_dated_in(&repo.root, &["commit", "--quiet", "-m", "layout"], 80);

    // The linked worktree checks the same layout out, then grows its own
    // ignored build output.
    let linked = repo.add_worktree("wt-linked", "linked/x");
    std::fs::create_dir_all(linked.join("node_modules/left-pad")).expect("create linked modules");
    std::fs::write(
        linked.join("node_modules/left-pad/index.js"),
        "module.exports = 2;\n",
    )
    .expect("write linked module");

    // Both trees are moved out of the activity window: this test is about the
    // Git facts, and a fresh mtime would add an unrelated Review.
    backdate_tree(&repo.root, 30);
    backdate_tree(&linked, 30);
    repo
}

/// The artifact named `name` whose project root is the worktree ending in
/// `worktree_leaf`.
///
/// Git reports `/private/var/...` for a `/var/...` path on macOS, so the paths
/// are matched by their last component rather than by string equality.
fn artifact_at<'a>(
    snapshot: &'a ProjectSnapshot,
    worktree_leaf: &str,
    name: &str,
) -> &'a ArtifactRecord {
    snapshot
        .artifacts
        .iter()
        .find(|artifact| {
            artifact.path.ends_with(name)
                && Path::new(&artifact.project_root)
                    .file_name()
                    .is_some_and(|leaf| leaf.to_string_lossy() == worktree_leaf)
        })
        .unwrap_or_else(|| panic!("no {name} under {worktree_leaf}; got {:?}", paths(snapshot)))
}

fn paths(snapshot: &ProjectSnapshot) -> Vec<String> {
    snapshot
        .artifacts
        .iter()
        .map(|artifact| artifact.path.clone())
        .collect()
}

fn codes(record: &ArtifactRecord) -> Vec<&'static str> {
    record
        .safety
        .reasons
        .iter()
        .map(|reason| reason.code.as_str())
        .collect()
}

#[test]
fn a_scan_reads_worktrees_and_their_artifacts_from_a_real_repository() {
    let repo = build_repo("scan");
    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");

    // ---- the worktrees ----
    assert_eq!(snapshot.worktrees.len(), 2, "{:?}", snapshot.worktrees);
    let main = &snapshot.worktrees[0];
    assert!(main.is_main);
    assert_eq!(
        main.safety.status,
        SafetyStatus::Unsafe,
        "the main worktree is never deletable"
    );
    assert!(
        main.safety
            .reasons
            .iter()
            .any(|reason| reason.code == ReasonCode::WtMain),
        "{:?}",
        main.safety.reasons
    );
    let linked = snapshot
        .worktrees
        .iter()
        .find(|record| record.path.ends_with("wt-linked"))
        .expect("the linked worktree is reported");
    assert!(!linked.is_main);
    assert_eq!(linked.branch.as_deref(), Some("linked/x"));
    assert!(!linked.is_prunable);

    // ---- the ignored build output, twice, each under its own root (D8) ----
    let main_modules = artifact_at(&snapshot, "repo", "node_modules");
    assert_eq!(main_modules.kind, "node_modules");
    assert_eq!(main_modules.ecosystem, "node");
    assert_eq!(main_modules.git_ignored, Some(true));
    assert_eq!(main_modules.git_tracked, Some(false));
    assert_eq!(
        main_modules.safety.status,
        SafetyStatus::Safe,
        "codes {:?}",
        codes(main_modules)
    );
    assert!(codes(main_modules).contains(&"af.git_ignored"));
    assert!(codes(main_modules).contains(&"af.rebuildable"));
    assert_eq!(main_modules.file_count, 1);
    assert!(main_modules.size_bytes.is_some_and(|bytes| bytes > 0));

    let linked_modules = artifact_at(&snapshot, "wt-linked", "node_modules");
    assert_eq!(linked_modules.safety.status, SafetyStatus::Safe);
    assert_ne!(
        linked_modules.path, main_modules.path,
        "each worktree is scanned under its own root"
    );
    assert_ne!(
        linked_modules.project_root, main_modules.project_root,
        "a linked worktree is not the main worktree's project root"
    );

    // ---- the same name that Git tracks is not an artifact (D7) ----
    let tracked = artifact_at(&snapshot, "repo", "dist");
    assert_eq!(tracked.git_tracked, Some(true));
    assert_eq!(tracked.git_ignored, Some(false));
    assert_eq!(tracked.safety.status, SafetyStatus::Unsafe);
    assert!(
        tracked
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code == ReasonCode::AfGitTracked),
        "{:?}",
        tracked.safety.reasons
    );

    // ---- the walk never descends into an artifact (D8) ----
    for artifact in &snapshot.artifacts {
        let inside = artifact
            .path
            .trim_end_matches('/')
            .split('/')
            .collect::<Vec<_>>();
        assert!(
            !inside[..inside.len().saturating_sub(1)].contains(&"node_modules"),
            "the walk descended into {}",
            artifact.path
        );
    }

    // ---- a healthy repository produces no downgrade warnings ----
    // A failing `git ls-files` / `check-ignore` would have produced a
    // `cannot_verify` reason and a Review verdict instead of the Safe ones above.
    assert_eq!(snapshot.warnings, Vec::<String>::new());
}

#[test]
fn a_clean_unmerged_worktree_with_only_generated_ignored_entries_is_safe() {
    // The branch is not merged and has no upstream. The checkout still keeps the
    // branch ref when it is removed, and the ignored `node_modules` is a Safe
    // artifact record; the ignored `.private-dependencies` holds only an empty
    // lock file. That is the branch-ref-preserved case, not a loss of work.
    let repo = Repo::new("reclaimable");
    std::fs::write(
        repo.root.join(".gitignore"),
        "node_modules/\n.private-dependencies/\n",
    )
    .expect("write .gitignore");
    std::fs::write(repo.root.join("package.json"), "{}\n").expect("write manifest");
    std::fs::write(repo.root.join("src.js"), "console.log(1);\n").expect("write source");
    repo.git(&["add", ".gitignore", "package.json", "src.js"]);
    repo.git_dated_in(&repo.root, &["commit", "--quiet", "-m", "layout"], 90);

    let linked = repo.add_worktree("wt-reclaim", "feature/reclaim");
    std::fs::write(linked.join("feature.js"), "console.log(2);\n").expect("write feature");
    repo.git_in(&linked, &["add", "feature.js"]);
    repo.git_dated_in(&linked, &["commit", "--quiet", "-m", "feature"], 80);

    std::fs::create_dir_all(linked.join("node_modules/left-pad")).expect("create node_modules");
    std::fs::write(
        linked.join("node_modules/left-pad/index.js"),
        "module.exports = 1;\n",
    )
    .expect("write module");
    std::fs::create_dir_all(linked.join(".private-dependencies")).expect("create private deps");
    std::fs::write(linked.join(".private-dependencies/prepare.lock"), "").expect("write lock");
    backdate_tree(&repo.root, 30);
    backdate_tree(&linked, 30);

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    let record = snapshot
        .worktrees
        .iter()
        .find(|worktree| worktree.path.ends_with("wt-reclaim"))
        .expect("the linked worktree is reported");

    assert!(!record.is_main);
    assert_eq!(record.branch.as_deref(), Some("feature/reclaim"));
    assert_eq!(record.merged_into_default, Some(false));
    assert!(!record.has_upstream);
    assert_eq!(record.dirty_files, 0);
    assert_eq!(record.untracked_files, 0);
    assert_eq!(
        record.safety.status,
        SafetyStatus::Safe,
        "codes {:?}",
        record
            .safety
            .reasons
            .iter()
            .map(|reason| reason.code.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        record
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code == ReasonCode::WtReclaimableClean),
        "{:?}",
        record.safety.reasons
    );
    assert!(
        !record.safety.reasons.iter().any(|reason| {
            reason.code == ReasonCode::WtUnmerged || reason.code == ReasonCode::WtNoUpstream
        }),
        "the branch-only Review reasons must be replaced: {:?}",
        record.safety.reasons
    );

    let modules = artifact_at(&snapshot, "wt-reclaim", "node_modules");
    assert_eq!(modules.safety.status, SafetyStatus::Safe);
    assert!(
        repo.git_try_in(
            &linked,
            &["rev-parse", "--verify", "refs/heads/feature/reclaim"]
        )
        .status
        .success(),
        "removal keeps the branch ref; the fixture must have one"
    );
}

#[test]
fn a_credential_hidden_by_gitignore_is_still_caught() {
    // The end-to-end version of the unit test: a real repository, a real `.gitignore`
    // that hides the file from Git, and a scan that has to notice anyway. The unit
    // test drives the decision with canned Git output; this one is the reason the
    // decision exists.
    let repo = build_repo("credentials");
    // `node_modules/` is in the `.gitignore` the fixture commits, so `git status`
    // reports nothing about this file.
    std::fs::write(
        repo.root.join("node_modules/left-pad/.env"),
        "API_KEY=live\n",
    )
    .expect("write the secret");

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    let artifact = artifact_at(&snapshot, "repo", "node_modules");

    assert_eq!(
        artifact.safety.status,
        SafetyStatus::Unsafe,
        "{:?}",
        artifact.safety.reasons
    );
    let reason = artifact
        .safety
        .reasons
        .iter()
        .find(|reason| reason.code == ReasonCode::AfCredentials)
        .expect("af.credentials");
    assert!(reason.evidence.contains(".env"), "{}", reason.evidence);
}

#[test]
fn an_unusable_path_is_rejected_with_a_specific_reason() {
    // An empty path, a missing path, and a non-repository must stay three
    // different answers (D3).
    assert!(matches!(
        scan_project("   ", &options()),
        Err(ScanError::Empty)
    ));

    let missing = std::env::temp_dir().join("worktree-cleaner-does-not-exist-1a2b3c");
    assert!(matches!(
        scan_project(&missing.display().to_string(), &options()),
        Err(ScanError::NotFound(_))
    ));

    let plain = tempfile::TempDir::new().expect("temp dir");
    match scan_project(&plain.path().display().to_string(), &options()) {
        Err(ScanError::NotAGitRepository(_)) => {}
        other => panic!("expected NotAGitRepository, got {other:?}"),
    }
}

#[test]
fn a_worktree_inside_the_system_trash_is_not_scanned() {
    // The case from a real scan of `remote-mic-app`: a worktree registered under
    // the wrong repository, trashed by the user, still listed by
    // `git worktree list` because the directory still exists. Git never marks
    // it prunable, so without the Trash boundary it is measured, reported and
    // offered for removal — inside the user's Trash.
    //
    // The fixture keeps its `.Trash` inside the throwaway base directory: the
    // test must prove the boundary without touching the real Trash.
    let repo = Repo::new("trash");
    let trashed = repo.add_worktree_at(&repo.base.join(".Trash").join("wt-trashed"), "trashed/x");
    backdate_tree(&repo.root, 30);
    backdate_tree(&trashed, 30);

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");

    assert_eq!(
        snapshot.worktrees.len(),
        1,
        "the trashed worktree must not be reported: {:?}",
        snapshot.worktrees
    );
    assert!(
        snapshot.worktrees[0].is_main,
        "the surviving entry is the main worktree"
    );
    assert!(
        snapshot.artifacts.is_empty(),
        "nothing under the Trash is walked either: {:?}",
        snapshot.artifacts
    );
    assert!(
        snapshot
            .warnings
            .iter()
            .any(|warning| warning.contains("Trash")),
        "the skip is reported, not silent: {:?}",
        snapshot.warnings
    );

    // The repository itself is untouched by the skip (D1): Git still lists both
    // worktrees; it is the scanner that leaves the Trashed one alone.
    assert_eq!(repo.worktree_paths().len(), 2);
}

#[test]
fn a_prunable_worktree_is_not_reported_as_a_size_timeout() {
    let repo = Repo::new("prunable-size");
    let linked = repo.add_worktree("wt-gone", "gone/x");
    std::fs::remove_dir_all(&linked).expect("remove linked checkout");
    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");

    let gone = snapshot
        .worktrees
        .iter()
        .find(|worktree| worktree.path.ends_with("wt-gone"))
        .expect("the prunable worktree is still listed");
    assert!(gone.is_prunable);
    assert_eq!(gone.size_bytes, None);
    assert!(
        snapshot
            .warnings
            .iter()
            .all(|warning| !warning.contains("size measurement")),
        "a missing checkout is not a slow size measurement: {:?}",
        snapshot.warnings
    );
}

#[test]
fn a_scan_of_a_real_repository_changes_nothing() {
    let repo = build_repo("read-only");
    let before_status = repo.stdout_of(&["status", "--porcelain=v2", "--branch"]);
    let before_worktrees = repo.stdout_of(&["worktree", "list", "--porcelain", "-z"]);
    let before_head = repo.stdout_of(&["rev-parse", "HEAD"]);

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    assert!(
        !snapshot.artifacts.is_empty(),
        "the scan should report at least one artifact"
    );

    assert_eq!(
        repo.stdout_of(&["status", "--porcelain=v2", "--branch"]),
        before_status,
        "git status is identical after a scan (D1)"
    );
    assert_eq!(
        repo.stdout_of(&["worktree", "list", "--porcelain", "-z"]),
        before_worktrees,
        "a scan never prunes or adds a worktree (D1)"
    );
    assert_eq!(repo.stdout_of(&["rev-parse", "HEAD"]), before_head);
    assert!(
        !repo.root.join(".git/index.lock").exists(),
        "a scan leaves no index lock behind"
    );
    assert!(repo.root.join("node_modules/left-pad/index.js").exists());
    assert!(repo.root.join("dist/generated.js").exists());
}

#[test]
fn a_credential_at_the_worktree_root_is_caught_by_the_worktree_check() {
    // The end-to-end counterpart of the unit test: a real ignored `.env` at the
    // root of a clean, merged, old linked worktree. `git status` says nothing
    // about it, and `git worktree remove` would delete it, so the worktree verdict
    // has to be Unsafe on its own — the artifact scanner never sees this path
    // because `.env` is not an artifact directory name.
    let repo = Repo::new("worktree-credential-root");
    std::fs::write(repo.root.join(".gitignore"), ".env\n").expect("write .gitignore");
    repo.git(&["add", ".gitignore"]);
    repo.git(&["commit", "--quiet", "-m", "ignore the local env"]);

    let linked = repo.add_worktree("wt-credential", "credential/x");
    std::fs::write(linked.join(".env"), "API_KEY=live\n").expect("write the secret");
    backdate_tree(&repo.root, 30);
    backdate_tree(&linked, 30);

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    let record = snapshot
        .worktrees
        .iter()
        .find(|record| record.path.ends_with("wt-credential"))
        .expect("the linked worktree");
    assert_eq!(
        record.safety.status,
        SafetyStatus::Unsafe,
        "{:?}",
        record.safety.reasons
    );
    let reason = record
        .safety
        .reasons
        .iter()
        .find(|reason| reason.code == ReasonCode::WtCredentials)
        .expect("wt.credentials");
    assert!(reason.evidence.contains(".env"), "{}", reason.evidence);
}

#[test]
fn a_worktree_inside_the_main_one_is_scanned_once_and_owns_its_artifacts() {
    // The layout the app actually runs in — every worktree under `<repo>/.worktree/`
    // — is the one the other fixtures avoid, because a worktree beside the repository
    // cannot collide with the repository's own walk. Here it can: the main walk
    // reaches `.worktree/feat/node_modules` too, and reported it a second time —
    // spelled `…\.worktree\feat\node_modules`, and recorded as the main worktree's
    // artifact. The plan then held two entries for one directory, the second one
    // attributed to a worktree that was about to delete it anyway, which is how one
    // directory became one real deletion and one "vanished" in the audit log.
    let repo = Repo::new("nested-worktree");
    std::fs::write(repo.root.join(".gitignore"), "node_modules/\n").expect("write .gitignore");
    std::fs::write(repo.root.join("package.json"), "{}\n").expect("write manifest");
    repo.git(&["add", ".gitignore", "package.json"]);
    repo.git_dated_in(&repo.root, &["commit", "--quiet", "-m", "layout"], 80);

    let nested = repo.add_worktree_at(&repo.root.join(".worktree").join("feat"), "feat/x");
    std::fs::create_dir_all(nested.join("node_modules/left-pad")).expect("create modules");
    std::fs::write(
        nested.join("node_modules/left-pad/index.js"),
        "module.exports = 1;\n",
    )
    .expect("write module");

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    let found: Vec<&ArtifactRecord> = snapshot
        .artifacts
        .iter()
        .filter(|artifact| artifact.path.ends_with("node_modules"))
        .collect();

    assert_eq!(
        found.len(),
        1,
        "one directory, one record: {:?}",
        found.iter().map(|a| a.path.as_str()).collect::<Vec<_>>()
    );
    // Owned by the worktree it sits in. That attribution is what lets the plan fold
    // the artifact into that worktree's removal instead of scheduling a second
    // deletion for a directory the removal is about to take.
    let owner = found[0].worktree_path.as_deref().unwrap_or_default();
    assert!(
        owner.ends_with("feat"),
        "the artifact is attributed to {owner}, not to the worktree holding it"
    );
}

/// A Windows host commonly checks a worktree out with `core.autocrlf=true`.
/// The files then have CRLF while the index has LF; that is not an uncommitted
/// change. The transport must carry the checkout's line-ending setting into its
/// isolated libgit2 config.
#[cfg(windows)]
#[test]
fn a_crlf_checkout_from_the_host_config_is_not_dirty() {
    let repo = Repo::new_with_host_autocrlf("host-autocrlf");
    let linked = repo.add_worktree("wt-crlf", "crlf");
    let content = std::fs::read(linked.join("a.txt")).expect("read the checked-out file");
    if !content.windows(2).any(|pair| pair == b"\r\n") {
        // The host did not convert this checkout; the scenario is absent.
        return;
    }

    let snapshot = scan_project(&repo.root.display().to_string(), &options()).expect("scan");
    let record = snapshot
        .worktrees
        .iter()
        .find(|record| !record.is_main && record.path.ends_with("wt-crlf"))
        .expect("the linked worktree is reported");

    assert_eq!(record.dirty_files, 0, "CRLF is the checkout, not a change");
    assert!(
        !record
            .safety
            .reasons
            .iter()
            .any(|reason| reason.code == ReasonCode::WtDirty),
        "the checkout setting must not produce wt.dirty"
    );
    assert_eq!(
        record.safety.status,
        SafetyStatus::Safe,
        "a clean, merged worktree must stay Safe: {:?}",
        record.safety.reasons
    );
}
