<script setup lang="ts">
import { computed } from "vue";
import {
  artifacts,
  cacheSnapshot,
  canOpen,
  counts,
  executing,
  goTo,
  history,
  isDemoData,
  lastResult,
  projectPath,
  resetToWelcome,
  scanState,
  selectedSummary,
  settings,
  snapshot,
  startScan,
  view,
  worktrees,
  workspaceSnapshot,
  buildCacheSnapshot,
  selectedBuildCaches,
  simulatorSnapshot,
  selectedSimulators,
  toolDataSnapshot,
  containerSnapshot,
  virtualMachineSnapshot,
  type ViewKey
} from "./state";
import { homePath } from "./format";
import { messages, type Messages } from "./i18n";
import { isDesktop } from "./platform";
import { updateState } from "./update";
import brandLogo from "./assets/brand.svg";
import WelcomeView from "./views/WelcomeView.vue";
import ScanningView from "./views/ScanningView.vue";
import WorkspaceView from "./views/WorkspaceView.vue";
import OverviewView from "./views/OverviewView.vue";
import WorktreesView from "./views/WorktreesView.vue";
import ArtifactsView from "./views/ArtifactsView.vue";
import CacheView from "./views/CacheView.vue";
import BuildCachesView from "./views/BuildCachesView.vue";
import SimulatorView from "./views/SimulatorView.vue";
import ToolDataView from "./views/ToolDataView.vue";
import ContainerView from "./views/ContainerView.vue";
import VirtualMachineView from "./views/VirtualMachineView.vue";
import HygieneView from "./views/HygieneView.vue";
import CleanupPlanView from "./views/CleanupPlanView.vue";
import RetireCloneView from "./views/RetireCloneView.vue";
import ResultView from "./views/ResultView.vue";
import HistoryView from "./views/HistoryView.vue";
import SettingsView from "./views/SettingsView.vue";

const VIEWS = {
  welcome: WelcomeView,
  scanning: ScanningView,
  workspace: WorkspaceView,
  overview: OverviewView,
  worktrees: WorktreesView,
  artifacts: ArtifactsView,
  caches: CacheView,
  buildCaches: BuildCachesView,
  simulators: SimulatorView,
  toolData: ToolDataView,
  containers: ContainerView,
  virtualMachines: VirtualMachineView,
  hygiene: HygieneView,
  plan: CleanupPlanView,
  retire: RetireCloneView,
  result: ResultView,
  history: HistoryView,
  settings: SettingsView
};

const currentView = computed(() => VIEWS[view.value]);

// Keys, not labels: the language can change while the app is running, so the
// text has to be looked up during rendering rather than captured here.
const NAV: Array<{ key: ViewKey; label: keyof Messages["nav"] }> = [
  { key: "welcome", label: "project" },
  { key: "workspace", label: "workspace" },
  { key: "overview", label: "overview" },
  { key: "worktrees", label: "worktrees" },
  { key: "artifacts", label: "artifacts" },
  { key: "caches", label: "caches" },
  { key: "buildCaches", label: "buildCaches" },
  { key: "simulators", label: "simulators" },
  { key: "toolData", label: "toolData" },
  { key: "containers", label: "containers" },
  { key: "virtualMachines", label: "virtualMachines" },
  { key: "hygiene", label: "hygiene" },
  { key: "plan", label: "plan" },
  { key: "result", label: "result" },
  { key: "history", label: "history" },
  { key: "settings", label: "settings" }
];

const totals = computed(() => ({
  safe: counts.value.worktree.Safe + counts.value.artifact.Safe,
  review: counts.value.worktree.Review + counts.value.artifact.Review,
  unsafe: counts.value.worktree.Unsafe + counts.value.artifact.Unsafe
}));

const hasSnapshot = computed(() => snapshot.value !== null);

const desktop = isDesktop();

function navCount(key: ViewKey): string {
  switch (key) {
    case "workspace":
      return `${workspaceSnapshot.value?.repositories.length ?? ""}`;
    case "worktrees":
      return `${worktrees.value.length}`;
    case "artifacts":
      return `${artifacts.value.length}`;
    case "caches": {
      const minBytes = settings.min_artifact_mb * 1024 * 1024;
      const visible = (cacheSnapshot.value?.records ?? []).filter(
        (record) =>
          record.size_bytes === null ||
          record.size_bytes >= minBytes ||
          record.safety.status === "Unsafe"
      ).length;
      return visible > 0 ? `${visible}` : "";
    }
    case "buildCaches": {
      const minBytes = settings.min_artifact_mb * 1024 * 1024;
      const visible = (buildCacheSnapshot.value?.records ?? []).filter(
        (record) =>
          record.size_bytes === null ||
          record.size_bytes >= minBytes ||
          record.safety.status === "Unsafe"
      ).length;
      return visible > 0 ? `${visible}` : "";
    }
    case "simulators": {
      const count = simulatorSnapshot.value?.records.length ?? 0;
      return count > 0 ? `${count}` : selectedSimulators.value.length > 0 ? `${selectedSimulators.value.length}` : "";
    }
    case "toolData":
      return `${toolDataSnapshot.value?.records.length ?? ""}`;
    case "containers":
      return `${containerSnapshot.value?.rows.length ?? ""}`;
    case "virtualMachines":
      return `${virtualMachineSnapshot.value?.records.length ?? ""}`;
    case "hygiene": {
      // What is broken, not what was checked: a page whose badge counted 22
      // compliant rules would say nothing a reader needs.
      const broken = snapshot.value?.hygiene.rules.filter((rule) => rule.level === "violation").length ?? 0;
      return broken > 0 ? `${broken}` : "";
    }
    case "plan": {
      const picked =
        selectedSummary.value.worktrees +
        selectedSummary.value.artifacts +
        selectedBuildCaches.value.length;
      return picked > 0 ? `${picked}` : "";
    }
    case "result":
      return lastResult.value.length > 0 ? `${lastResult.value.length}` : "";
    case "history":
      return `${history.value.length}`;
    default:
      return "";
  }
}

function rescan() {
  startScan(projectPath.value, undefined, false);
}
</script>

<template>
  <div class="app">
    <!-- `data-tauri-drag-region="deep"`: the window has no title bar on macOS, so
         the chrome that is left — this column and the header — is what a drag grabs,
         including its text and badges. Clickable children (buttons, links, fields)
         keep their own clicks, so the nav and the actions still work. -->
    <aside class="sidebar" data-tauri-drag-region="deep">
      <div class="brand">
        <img class="brand__mark" :src="brandLogo" alt="" />
        <div class="brand__text">
          <div class="brand__name">{{ messages.app.name }}</div>
          <div v-if="messages.app.tagline" class="brand__sub">{{ messages.app.tagline }}</div>
          <!-- The version belongs to the name, not to the fine print at the bottom:
               it identifies what this window is, and at the foot it read as one more
               note beside the read-only advisory. -->
          <div class="brand__ver">{{ messages.app.versionNote }}</div>
        </div>
      </div>

      <nav class="nav">
        <button
          v-for="item in NAV"
          :key="item.key"
          :data-view="item.key"
          class="nav__item"
          :class="view === item.key ? 'is-active' : ''"
          :disabled="executing || !canOpen(item.key)"
          @click="goTo(item.key)"
        >
          <span>{{ messages.nav[item.label] }}</span>
          <span class="nav__count">{{ navCount(item.key) }}</span>
        </button>
      </nav>

      <div class="sidebar__foot">
        <p class="sidebar__note">{{ messages.app.readOnlyNote }}</p>
        <p v-if="!desktop" class="sidebar__note">{{ messages.app.previewNote }}</p>
      </div>
    </aside>

    <main class="main">
      <header class="topbar" data-tauri-drag-region="deep">
        <!-- The path is shown whenever there is one, including *during* a scan:
             `projectPath` is set before the scan starts, and a bar that says "no
             project selected" while the app is visibly scanning that project
             reads as a bug. The counts and the actions wait for the result. -->
        <template v-if="view === 'caches'">
          <span class="topbar__path">{{ messages.caches.title }}</span>
          <span class="faint tiny">{{ messages.caches.inventoryHint }}</span>
        </template>
        <template v-else-if="view === 'simulators'">
          <span class="topbar__path">{{ messages.simulators.title }}</span>
          <span class="faint tiny">{{ messages.simulators.inventoryHint }}</span>
        </template>
        <template v-else-if="view === 'toolData'">
          <span class="topbar__path">{{ messages.toolData.title }}</span>
          <span class="faint tiny">{{ messages.toolData.inventoryHint }}</span>
        </template>
        <template v-else-if="view === 'containers'">
          <span class="topbar__path">{{ messages.containers.title }}</span>
          <span class="faint tiny">{{ messages.containers.inventoryHint }}</span>
        </template>
        <template v-else-if="view === 'virtualMachines'">
          <span class="topbar__path">{{ messages.virtualMachines.title }}</span>
          <span class="faint tiny">{{ messages.virtualMachines.inventoryHint }}</span>
        </template>
        <template v-else-if="projectPath">
          <span class="topbar__path" :title="projectPath">{{ homePath(projectPath) }}</span>
          <span v-if="scanState.running" class="faint tiny">{{ messages.scan.scanning }}</span>
          <span v-if="isDemoData" class="badge badge--accent">{{ messages.app.sampleData }}</span>
          <div v-if="hasSnapshot" class="topbar__group">
            <span class="badge badge--safe">{{ messages.status.short.Safe }} {{ totals.safe }}</span>
            <span class="badge badge--review">{{ messages.status.short.Review }} {{ totals.review }}</span>
            <span class="badge badge--unsafe">{{ messages.status.short.Unsafe }} {{ totals.unsafe }}</span>
          </div>
          <button v-if="hasSnapshot" class="btn" :disabled="executing" @click="rescan">{{ messages.common.rescan }}</button>
          <button v-if="hasSnapshot" class="btn" :disabled="executing" @click="resetToWelcome">{{ messages.app.switchProject }}</button>
          <button
            v-if="updateState.phase === 'available' || updateState.phase === 'ready'"
            class="btn btn--primary"
            data-update-available
            @click="goTo('settings')"
          >
            {{ messages.update.banner(updateState.version ?? "") }}
          </button>
        </template>
        <template v-else>
          <span class="topbar__path">{{ messages.app.noProject }}</span>
          <span class="faint tiny">{{ messages.app.pickRepository }}</span>
        </template>
      </header>

      <section class="content">
        <component :is="currentView" />
      </section>
    </main>
  </div>
</template>
