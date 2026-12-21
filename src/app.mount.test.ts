// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { createApp, nextTick } from "vue";
import App from "./App.vue";
import { messages } from "./i18n";
import { mockCacheSnapshot, mockGeneratedCacheSnapshot, mockSnapshot } from "./mock/snapshot";
import * as state from "./state";
import { AGENT_SKILL_TEXT } from "./skill";
import type { WorktreeRecord } from "./types";

// The other tests exercise modules in isolation; this one mounts the real app.
//
// It exists because a module-level mistake — a throw while settings load, a
// message table read before it is bound, a template that renders `undefined` —
// shows up nowhere else. The browser check (`pnpm test:theme`) would catch it,
// but only where a headless Chrome can actually run, and this runs everywhere.

function mountApp() {
  const host = document.createElement("div");
  document.body.append(host);
  const app = createApp(App);
  app.mount(host);
  return { app, host };
}

/** Let the pending promises behind a click settle. */
function settle() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("the app shell", () => {
  it("mounts and renders the navigation", async () => {
    const { app, host } = mountApp();
    await nextTick();

    const items = host.querySelectorAll(".nav__item");
    expect(items.length).toBeGreaterThan(0);
    // The welcome page is what a fresh start shows.
    expect(host.querySelector(".welcome")).not.toBeNull();

    app.unmount();
    host.remove();
  });

  it("mounts without reaching for the desktop backend", async () => {
    // In a browser there is no Tauri backend, and the shell must still render:
    // every `invoke` is behind the platform layer, which reports that instead of
    // calling into nothing.
    const { app, host } = mountApp();
    await nextTick();

    expect("__TAURI_INTERNALS__" in window).toBe(false);
    // The sidebar says so rather than pretending the pages are live.
    expect(host.textContent).toContain("Browser preview");

    app.unmount();
    host.remove();
  });

  it("answers a click on the folder picker instead of doing nothing", async () => {
    // The button used to fill in a sample path, which is why a click that opened
    // nothing looked like a working button. It now asks the platform for a
    // folder, and where there is no picker it has to say so — a click with no
    // visible effect is the failure this guards against.
    const { app, host } = mountApp();
    await nextTick();

    const button = host.querySelector<HTMLButtonElement>('[data-action="choose-folder"]');
    expect(button, "the folder picker button is missing").not.toBeNull();
    expect(host.querySelector(".field__hint--warn")).toBeNull();

    button?.click();
    await settle();

    expect(host.querySelector(".field__hint--warn")?.textContent?.trim()).toBeTruthy();

    app.unmount();
    host.remove();
  });

  it("keeps the scan button disabled until a path is typed", async () => {
    const { app, host } = mountApp();
    await nextTick();

    const start = host.querySelector<HTMLButtonElement>('[data-action="start-scan"]');
    expect(start?.disabled).toBe(true);

    const field = host.querySelector<HTMLInputElement>(".input--mono");
    expect(field).not.toBeNull();
    field!.value = "/tmp/some-repo";
    field!.dispatchEvent(new Event("input"));
    await nextTick();

    expect(start?.disabled).toBe(false);

    app.unmount();
    host.remove();
  });

  it("gives every hygiene rule a title and every finding a sentence", async () => {
    // The page reads its copy straight from the message table, keyed by rule. A
    // key the table does not have renders an empty title or an empty fix line,
    // which is invisible in a type check but makes the page useless — and the one
    // id that carries a dot (`B1.1`) is the one a dotted key cannot hold.
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.view.value = "hygiene";
    await nextTick();

    const heads = [...host.querySelectorAll(".group-head")];
    expect(heads.length).toBeGreaterThan(5);
    for (const head of heads) {
      const rule = head.querySelector(".chip")?.textContent?.trim() ?? "";
      const title = head.querySelector(".group-head__path")?.textContent?.trim() ?? "";
      expect(title.length, `${rule} has no title`).toBeGreaterThan(0);
      expect(title, `${rule} fell back to its bare id`).not.toBe(rule);
    }
    // The dotted id is among them, so this covers the mapping and not just the
    // rules whose ids happen to be plain letters and digits.
    expect(heads.map((head) => head.querySelector(".chip")?.textContent?.trim())).toContain("B1.1");

    const text = host.textContent ?? "";
    expect(text).not.toContain("undefined");
    // Each finding carries its own sentence, not just its evidence line.
    expect(text).not.toContain("Fix: \n");

    app.unmount();
    host.remove();
    state.view.value = "welcome";
    state.snapshot.value = null;
  });

  it("does not offer a cleanup action it cannot carry out", async () => {
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.view.value = "plan";
    await nextTick();

    const button = host.querySelector<HTMLButtonElement>('[data-action="run-cleanup"]');
    expect(button, "the run button is missing").not.toBeNull();
    // A preview cannot reach the file system. Offering the button and failing on press
    // would be the same "a click that does nothing" the picker was rewritten to fix.
    expect(button?.disabled).toBe(true);
    expect(host.querySelector(".notice")?.textContent?.trim()).toBeTruthy();

    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("says on the worktree page when the repository will refill", async () => {
    // A cleanup that leaves the cause in place is repeated next month, and the second
    // pass is where a tool loses its credibility. The count comes from the core's own
    // hygiene verdict (`hygiene.rules`), not from a re-count in the view, so the page
    // and the audit cannot drift apart.
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.view.value = "worktrees";
    await nextTick();

    const violated = mockSnapshot.hygiene.rules.filter((rule) => rule.level === "violation").length;
    expect(violated, "the sample snapshot no longer has a violation to show").toBeGreaterThan(0);

    const banner = host.querySelector<HTMLElement>(".banner.banner--warn");
    expect(banner, "the refill banner is missing").not.toBeNull();
    expect(banner?.textContent).toContain(String(violated));

    const action = banner?.querySelector<HTMLButtonElement>("button");
    action?.click();
    await nextTick();
    expect(state.view.value, "the banner does not lead to the hygiene page").toBe("hygiene");

    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("groups Review worktrees and offers group actions only for the safe loss profiles", async () => {
    // A Review row is not automatically selected, but a reader should not have to
    // click through every clean worktree in the repository. The groups preserve the
    // verdict while making the clean and untracked groups actionable in one step.
    const { app, host } = mountApp();
    const reviewBase = mockSnapshot.worktrees.find((item) => item.safety.status === "Review");
    expect(reviewBase, "the sample snapshot no longer has a Review worktree").toBeDefined();
    const batch = {
      ...(reviewBase as WorktreeRecord),
      path: `${mockSnapshot.root}--review-batch-0`,
      branch: "review/batch-0",
      is_main: false,
      is_detached: false,
      is_locked: false,
      is_prunable: false,
      dirty_files: 0,
      untracked_files: 0,
      untracked_file_list: [],
      merged_into_default: false,
      last_updated_at: null,
      safety: {
        status: "Review" as const,
        reasons: [
          { code: "wt.unmerged" as const, severity: "Review" as const, text: "not merged", evidence: "fixture" }
        ]
      }
    };
    const batchRecords = Array.from({ length: 4 }, (_, index) => ({
      ...batch,
      path: `${mockSnapshot.root}--review-batch-${index}`,
      branch: `review/batch-${index}`
    }));
    const untracked = {
      ...batch,
      path: `${mockSnapshot.root}--review-untracked`,
      branch: "review/untracked",
      untracked_files: 1,
      untracked_file_list: ["notes/scratch.md"],
      safety: {
        status: "Review" as const,
        reasons: [
          { code: "wt.untracked" as const, severity: "Review" as const, text: "untracked", evidence: "1 untracked file" },
          { code: "wt.unmerged" as const, severity: "Review" as const, text: "not merged", evidence: "fixture" }
        ]
      }
    };
    state.snapshot.value = {
      ...mockSnapshot,
      worktrees: [...mockSnapshot.worktrees, ...batchRecords, untracked]
    };
    state.selectedWorktrees.value = [];
    state.selectedArtifacts.value = [];
    state.view.value = "worktrees";
    await nextTick();

    const reviewTab = [...host.querySelectorAll<HTMLButtonElement>(".segmented button")].find((button) =>
      button.textContent?.includes(messages.worktrees.filterReview(0).replace(/\d+/g, "").trim())
    );
    expect(reviewTab, "the Review filter is missing").toBeDefined();
    reviewTab?.click();
    await nextTick();

    const batchHead = host.querySelector<HTMLElement>('[data-review-group="batch"]');
    const untrackedHead = host.querySelector<HTMLElement>('[data-review-group="untracked"]');
    const attentionHead = host.querySelector<HTMLElement>('[data-review-group="attention"]');
    expect(batchHead).not.toBeNull();
    expect(untrackedHead).not.toBeNull();
    expect(attentionHead).not.toBeNull();
    expect(state.selectedWorktrees.value).not.toContain(batch.path);
    expect(state.selectedWorktrees.value).not.toContain(untracked.path);
    expect(attentionHead?.querySelector("button"), "attention rows must stay individual").toBeNull();

    batchHead?.querySelector<HTMLButtonElement>("button")?.click();
    await nextTick();
    for (const record of batchRecords) {
      expect(state.selectedWorktrees.value).toContain(record.path);
    }
    expect(state.selectedWorktrees.value).not.toContain(untracked.path);

    untrackedHead?.querySelector<HTMLButtonElement>("button")?.click();
    await nextTick();
    expect(state.selectedWorktrees.value).toContain(untracked.path);

    state.view.value = "plan";
    await nextTick();
    const planBatch = [...host.querySelectorAll<HTMLElement>(".plan-removal-group")].find(
      (group) => group.querySelector('[data-plan-group="batch"]') !== null
    );
    expect(planBatch, "the plan page lost the batch group").toBeDefined();
    expect(planBatch?.querySelectorAll(".plan-item").length, "a long clean group starts folded").toBe(0);
    planBatch?.querySelector<HTMLButtonElement>("button")?.click();
    await nextTick();
    expect(planBatch?.querySelectorAll(".plan-item").length).toBe(4);
    expect(host.querySelector('[data-plan-group="untracked"]')).not.toBeNull();

    state.selectedWorktrees.value = [];
    state.selectedArtifacts.value = [];
    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("offers to reselect Safe items when a previous run left the selection empty", async () => {
    // A cleanup clears the selection so nothing runs twice by accident. The Safe
    // verdicts remain valid, so the overview must let the reader add them back
    // without re-selecting every row by hand.
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.selectedWorktrees.value = [];
    state.selectedArtifacts.value = [];
    state.view.value = "overview";
    await nextTick();

    const reselect = [...host.querySelectorAll<HTMLButtonElement>(".btn")].find((button) =>
      button.textContent?.includes(messages.overview.selectAllSafe)
    );
    expect(reselect, "the overview has no Safe reselection action").toBeDefined();
    reselect?.click();
    await nextTick();

    expect(state.selectedWorktrees.value.length + state.selectedArtifacts.value.length).toBeGreaterThan(0);
    expect(host.textContent).not.toContain(messages.overview.selectAllSafe);

    state.selectedWorktrees.value = [];
    state.selectedArtifacts.value = [];
    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("says clearly that nothing was deleted when every item was skipped", async () => {
    // The result page used to say "Cleanup complete" for a run where every item
    // was skipped, which made a safe no-op look like a deletion. The verdict
    // must be on the page before the counts are read.
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.projectPath.value = mockSnapshot.root;
    state.lastResult.value = [
      {
        action: "trash-move",
        target: `${mockSnapshot.root}/dist`,
        result: "skipped",
        detail_code: "artifact.no_longer_safe",
        detail_args: { reason: "af.cannot_verify" },
        detail: null,
        size_bytes: 1
      },
      {
        action: "trash-move",
        target: `${mockSnapshot.root}/.turbo`,
        result: "skipped",
        detail_code: "artifact.no_longer_safe",
        detail_args: { reason: "af.recent_activity" },
        detail: null,
        size_bytes: 1
      }
    ];
    state.resultSummary.value = { freed: 0, freed_unknown: 0, trash_bytes: 0, trash_unknown: 0, reclaimable: 0, reclaimable_unknown: 0, trashed: 0, removed: 0, failed: 2 };
    state.view.value = "result";
    await nextTick();

    const hero = host.querySelector<HTMLElement>(".result-hero");
    expect(hero, "the no-deletion outcome summary is missing").not.toBeNull();
    expect(hero?.classList.contains("result-hero--partial")).toBe(true);
    expect(hero?.textContent).toContain("Cleanup finished with skipped items");
    expect(hero?.textContent).toContain("2");
    expect(hero?.textContent).toContain("Largest items not deleted");
    expect(host.querySelector(".result-hero--success")).toBeNull();

    state.lastResult.value = [];
    state.resultSummary.value = { freed: 0, freed_unknown: 0, trash_bytes: 0, trash_unknown: 0, reclaimable: 0, reclaimable_unknown: 0, trashed: 0, removed: 0, failed: 0 };
    state.projectPath.value = "";
    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("shows discovered repositories as a launcher, not a batch cleanup", async () => {
    const { app, host } = mountApp();
    state.workspaceSnapshot.value = {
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
    state.view.value = "workspace";
    await nextTick();

    expect(host.textContent).toContain("Repositories");
    expect(host.textContent).toContain("sayall-private-platform");
    expect(host.textContent).toContain("37 worktrees");
    expect(host.querySelectorAll(".item-row").length).toBe(2);

    state.view.value = "welcome";
    state.workspaceSnapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("offers the clone-level retirement confirmation", async () => {
    const { app, host } = mountApp();
    state.snapshot.value = {
      ...mockSnapshot,
      clone_retirement: {
        eligible: true,
        main_path: mockSnapshot.root,
        linked_worktrees: [],
        reasons: [
          {
            code: "cl.eligible",
            severity: "Safe",
            text: "the clone can be retired",
            evidence: "main worktree is clean"
          }
        ]
      }
    };
    state.projectPath.value = mockSnapshot.root;
    state.view.value = "overview";
    await nextTick();

    const open = Array.from(host.querySelectorAll<HTMLButtonElement>("button")).find((button) =>
      button.textContent?.includes(messages.retire.confirm)
    );
    expect(open, "the retirement action is missing from the overview").toBeDefined();
    open!.click();
    await nextTick();

    expect(host.textContent).toContain(messages.retire.title);
    expect(host.textContent).toContain(messages.retire.acknowledge);
    expect(host.textContent).toContain(messages.retire.mainWorktree);

    state.snapshot.value = null;
    state.projectPath.value = "";
    state.view.value = "welcome";
    app.unmount();
    host.remove();
  });

  it("keeps the cache inventory separate from the project result", async () => {
    const { app, host } = mountApp();
    state.cacheSnapshot.value = mockCacheSnapshot;
    state.applyCacheDefaultSelection();
    state.view.value = "caches";
    await nextTick();

    expect(host.textContent).toContain("System caches");
    expect(host.querySelectorAll(".item-row").length).toBe(2);
    const known = mockCacheSnapshot.records.find((record) => record.safety.status === "Safe");
    const review = mockCacheSnapshot.records.find((record) => record.safety.status === "Review");
    expect(known).toBeDefined();
    expect(review).toBeDefined();
    expect(state.selectedCaches.value).toContain(known!.path);
    expect(state.selectedCaches.value).not.toContain(review!.path);

    state.view.value = "welcome";
    state.cacheSnapshot.value = null;
    state.selectedCaches.value = [];
    app.unmount();
    host.remove();
  });

  it("keeps the build-cache inventory separate from the project and system caches", async () => {
    const { app, host } = mountApp();
    state.buildCacheSnapshot.value = mockGeneratedCacheSnapshot;
    state.selectedBuildCaches.value = [mockGeneratedCacheSnapshot.records[0].path];
    state.view.value = "buildCaches";
    await nextTick();

    expect(host.textContent).toContain("Build caches");
    expect(host.querySelectorAll(".item-row").length).toBe(2);
    expect(host.textContent).toContain("host-build");
    expect(host.textContent).toContain("4.00 GB");

    state.view.value = "welcome";
    state.buildCacheSnapshot.value = null;
    state.selectedBuildCaches.value = [];
    app.unmount();
    host.remove();
  });

  it("shows selected build caches in the project confirmation", async () => {
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.buildCacheSnapshot.value = mockGeneratedCacheSnapshot;
    state.selectedBuildCaches.value = mockGeneratedCacheSnapshot.records.map(
      (record) => record.path
    );
    state.selectedWorktrees.value = [];
    state.selectedArtifacts.value = [];
    state.view.value = "plan";
    await nextTick();

    expect(host.textContent).toContain("Build caches");
    expect(host.textContent).toContain("host-build");
    // The word is the host's: "Trash" on macOS, "Recycle Bin" on Windows.
    expect(host.textContent).toContain(messages.plan.channelC);

    state.view.value = "welcome";
    state.snapshot.value = null;
    state.buildCacheSnapshot.value = null;
    state.selectedBuildCaches.value = [];
    app.unmount();
    host.remove();
  });

  it("shows the completed banner only when at least one item was handled", async () => {
    const { app, host } = mountApp();
    state.snapshot.value = mockSnapshot;
    state.projectPath.value = mockSnapshot.root;
    state.lastResult.value = [
      {
        action: "trash-move",
        target: `${mockSnapshot.root}/dist`,
        result: "ok",
        detail_code: "artifact.trashed",
        detail_args: {},
        detail: null,
        size_bytes: 1
      }
    ];
    state.resultSummary.value = { freed: 0, freed_unknown: 0, trash_bytes: 1, trash_unknown: 0, reclaimable: 1, reclaimable_unknown: 0, trashed: 1, removed: 0, failed: 0 };
    state.view.value = "result";
    await nextTick();

    const hero = host.querySelector<HTMLElement>(".result-hero");
    expect(hero, "the successful outcome summary is missing").not.toBeNull();
    expect(hero?.classList.contains("result-hero--success")).toBe(true);
    expect(hero?.textContent).toContain("Cleanup complete");
    expect(hero?.textContent).toContain("Largest items handled");
    expect(host.textContent).toContain(messages.result.stats.freedNow);
    // The word is the host's: "Trash" on macOS, "Recycle Bin" on Windows. The
    // table holds the resolved one, so this assertion is true on both.
    expect(host.textContent).toContain(messages.result.stats.inTrash);
    expect(host.querySelector(".result-hero--partial")).toBeNull();

    state.lastResult.value = [];
    state.resultSummary.value = { freed: 0, freed_unknown: 0, trash_bytes: 0, trash_unknown: 0, reclaimable: 0, reclaimable_unknown: 0, trashed: 0, removed: 0, failed: 0 };
    state.projectPath.value = "";
    state.view.value = "welcome";
    state.snapshot.value = null;
    app.unmount();
    host.remove();
  });

  it("offers the CLI install and skill copy actions in Settings", async () => {
    // The browser preview has no desktop host to install a launcher, so the
    // button must be disabled rather than failing on a click. Copying the skill
    // only needs the clipboard and works here too, against the bundled file.
    const writes: string[] = [];
    const originalClipboard = Object.getOwnPropertyDescriptor(navigator, "clipboard");
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: {
        writeText: async (text: string) => {
          writes.push(text);
        }
      }
    });

    const { app, host } = mountApp();
    state.view.value = "settings";
    await nextTick();

    const install = host.querySelector<HTMLButtonElement>('[data-action="install-cli"]');
    expect(install, "the Install CLI button is missing").not.toBeNull();
    expect(install?.disabled).toBe(true);

    const copy = host.querySelector<HTMLButtonElement>('[data-action="copy-skill"]');
    expect(copy, "the Copy skill button is missing").not.toBeNull();
    copy?.click();
    await settle();
    await nextTick();

    expect(writes).toHaveLength(1);
    expect(writes[0]).toBe(AGENT_SKILL_TEXT);
    expect(writes[0]).toContain("name: worktree-cleaner");
    expect(copy?.textContent).toContain(messages.common.copied);

    if (originalClipboard) {
      Object.defineProperty(navigator, "clipboard", originalClipboard);
    } else {
      delete (navigator as unknown as { clipboard?: unknown }).clipboard;
    }
    state.view.value = "welcome";
    app.unmount();
    host.remove();
  });
});
