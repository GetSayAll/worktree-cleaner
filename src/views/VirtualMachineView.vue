<script setup lang="ts">
import { computed, onMounted } from "vue";
import {
  executeErrorMessage,
  executeVirtualMachineCleanup,
  executing,
  goTo,
  logError,
  selectedVirtualMachines,
  settings,
  startVirtualMachineScan,
  toggleGroupVirtualMachines,
  toggleVirtualMachine,
  virtualMachineAcknowledged,
  virtualMachineError,
  virtualMachineLastResult,
  virtualMachinePlan,
  virtualMachineResultSummary,
  virtualMachineRoot,
  virtualMachineSample,
  virtualMachineScanning,
  virtualMachineSnapshot
} from "../state";
import RevealPathButton from "../components/RevealPathButton.vue";
import StatCard from "../components/StatCard.vue";
import {
  compareSizeNullsLast,
  detailText,
  formatBytes,
  formatCount,
  formatRelTime,
  pathMatchesRule,
  warningText
} from "../format";
import { messages } from "../i18n";
import { isDesktop, openTrash, pickDirectory } from "../platform";

const desktop = isDesktop();
const records = computed(() => virtualMachineSnapshot.value?.records ?? []);
const visibleRecords = computed(() =>
  [...records.value].sort(
    (a, b) => compareSizeNullsLast(a.size_bytes, b.size_bytes) || a.name.localeCompare(b.name)
  )
);
const selected = computed(() =>
  records.value.filter((record) => selectedVirtualMachines.value.includes(record.path))
);
const selectable = computed(() =>
  records.value.filter(
    (record) => !settings.whitelist_paths.some((rule) => pathMatchesRule(record.path, rule))
  )
);
const allSelected = computed(
  () =>
    selectable.value.length > 0 &&
    selectable.value.every((record) => selectedVirtualMachines.value.includes(record.path))
);
const totalBytes = computed(() =>
  visibleRecords.value.reduce((sum, record) => sum + (record.size_bytes ?? 0), 0)
);
const totalUnknown = computed(
  () => visibleRecords.value.filter((record) => record.size_bytes === null).length
);
const bundles = computed(
  () => visibleRecords.value.filter((record) => record.kind === "bundle").length
);
const disks = computed(
  () => visibleRecords.value.filter((record) => record.kind === "disk_image").length
);
const hasPlan = computed(
  () => virtualMachinePlan.value.deletions.length > 0 || virtualMachinePlan.value.blockers.length > 0
);
const canRun = computed(
  () =>
    desktop &&
    !virtualMachineScanning.value &&
    !executing.value &&
    virtualMachinePlan.value.deletions.length > 0 &&
    virtualMachinePlan.value.blockers.length === 0 &&
    virtualMachineAcknowledged.value
);

onMounted(() => {
  // The browser preview shows the sample. A desktop page waits for the reader to
  // choose a folder; walking a home directory without asking would be surprising.
  if (!desktop && !virtualMachineSnapshot.value) {
    void startVirtualMachineScan("");
  }
});

async function chooseFolder() {
  try {
    const picked = await pickDirectory(messages.virtualMachines.scopeTitle);
    if (picked !== null) {
      virtualMachineRoot.value = picked;
      void startVirtualMachineScan(picked);
    }
  } catch {
    // The page's scan failure notice covers the next state.
  }
}

function scan() {
  void startVirtualMachineScan(virtualMachineRoot.value);
}

function formatLabel(format: string): string {
  return (messages.virtualMachines.formats as Record<string, string>)[format] ?? format.toUpperCase();
}

async function openSystemTrash() {
  try {
    await openTrash();
  } catch {
    // The result card reports a failure; this action is optional.
  }
}
</script>

<template>
  <div class="stack page--wide">
    <div class="spread">
      <div>
        <h1>{{ messages.virtualMachines.title }}</h1>
        <p class="faint tiny">{{ messages.virtualMachines.lede }}</p>
      </div>
      <div class="row-wrap">
        <span v-if="virtualMachineSample" class="badge badge--accent">{{ messages.app.sampleData }}</span>
        <button class="btn" :disabled="virtualMachineScanning || executing" @click="scan">
          {{ virtualMachineScanning ? messages.virtualMachines.scanning : messages.virtualMachines.rescan }}
        </button>
      </div>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.virtualMachines.scopeTitle }}</h2>
        <span class="faint tiny">{{ messages.virtualMachines.scopeHint }}</span>
      </div>
      <div class="card__body">
        <div class="row-wrap">
          <input
            v-model="virtualMachineRoot"
            class="input input--mono"
            :placeholder="messages.virtualMachines.pathPlaceholder"
            @keyup.enter="scan"
          />
          <button class="btn" :disabled="virtualMachineScanning || executing" @click="chooseFolder">
            {{ messages.virtualMachines.chooseFolder }}
          </button>
          <button
            class="btn btn--primary"
            :disabled="!virtualMachineRoot.trim() || virtualMachineScanning || executing"
            @click="scan"
          >
            {{ messages.virtualMachines.scan }}
          </button>
        </div>
        <p v-if="!virtualMachineRoot.trim()" class="field__hint">
          {{ messages.virtualMachines.noScope }}
        </p>
      </div>
    </div>

    <p class="rules-summary">
      <strong>{{ messages.rules.shortLabel }}</strong>{{ messages.virtualMachines.rulesSummary }}
    </p>

    <div v-if="!desktop" class="notice">{{ messages.preview.notice }}</div>
    <div v-if="virtualMachineError" class="notice notice--unsafe">
      {{ messages.virtualMachines.scanFailed }}
    </div>
    <div v-if="executeErrorMessage" class="notice notice--unsafe">{{ executeErrorMessage }}</div>
    <p v-if="logError" class="notice notice--unsafe">{{ messages.errors.logWrite(logError) }}</p>

    <div class="stat-grid">
      <StatCard
        :label="messages.virtualMachines.stats.bundles"
        :value="String(bundles)"
        :sub="messages.virtualMachines.stats.bundlesSub"
      />
      <StatCard
        :label="messages.virtualMachines.stats.disks"
        :value="String(disks)"
        :sub="messages.virtualMachines.stats.disksSub"
      />
      <StatCard
        :label="messages.virtualMachines.stats.bytes"
        tone="accent"
        :value="formatBytes(totalBytes, { approximate: totalUnknown > 0 })"
        :sub="
          totalUnknown > 0
            ? messages.virtualMachines.stats.bytesUnknown(totalUnknown)
            : messages.virtualMachines.stats.bytesSub
        "
      />
    </div>

    <div
      v-for="warning in virtualMachineSnapshot?.warnings || []"
      :key="warning"
      class="banner banner--warn"
    >
      <span>⚠</span>
      <span>{{ warningText(warning) }}</span>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.virtualMachines.inventoryTitle }}</h2>
        <span class="faint tiny">{{ messages.virtualMachines.inventoryHint }}</span>
      </div>
      <div class="card__body card__body--flush">
        <div class="select-all">
          <input
            class="check"
            type="checkbox"
            :checked="allSelected"
            :disabled="selectable.length === 0 || executing"
            @change="toggleGroupVirtualMachines(selectable.map((record) => record.path), !allSelected)"
          />
          <span>{{ messages.virtualMachines.selectAll }}</span>
        </div>

        <div v-for="record in visibleRecords" :key="record.path" class="item-row">
          <div class="item-row__check">
            <input
              class="check"
              type="checkbox"
              :checked="selectedVirtualMachines.includes(record.path)"
              :disabled="executing || settings.whitelist_paths.some((rule) => pathMatchesRule(record.path, rule))"
              @change="toggleVirtualMachine(record.path)"
            />
          </div>
          <div class="item-row__main">
            <div class="item-row__head">
              <span class="chip">{{ formatLabel(record.format) }}</span>
              <span class="item-row__name" :title="record.path">{{ record.name }}</span>
            </div>
            <div class="item-row__meta">
              <span>{{ messages.virtualMachines.files(formatCount(record.file_count)) }}</span>
              <span>·</span>
              <span>{{ formatRelTime(record.last_updated_at) }}</span>
            </div>
            <div class="item-row__foot">
              <div class="item-row__reasons">
                <div class="reason reason--neutral">
                  <span class="reason__mark">·</span>
                  <span class="reason__text">{{ messages.virtualMachines.selectionRow }}</span>
                </div>
              </div>
              <RevealPathButton :path="record.path" />
            </div>
          </div>
          <div class="item-row__figures">
            <span class="item-row__size">{{ formatBytes(record.size_bytes) }}</span>
          </div>
        </div>
        <div v-if="visibleRecords.length === 0" class="empty">
          {{ messages.virtualMachines.empty }}
        </div>
      </div>
    </div>

    <div v-if="hasPlan" class="card">
      <div class="card__head">
        <h2>{{ messages.virtualMachines.planTitle }}</h2>
        <span class="faint tiny">{{ messages.virtualMachines.planHint }}</span>
      </div>
      <div class="card__body">
        <p class="faint tiny">{{ messages.virtualMachines.planLede }}</p>
        <p v-if="selected.length === 0" class="faint">{{ messages.virtualMachines.noSelection }}</p>
        <div v-for="item in virtualMachinePlan.deletions" :key="item.path" class="row-wrap" style="padding: 6px 0">
          <span class="chip">{{ formatLabel(item.format) }}</span>
          <span class="mono">{{ item.name }}</span>
          <span class="numeric faint">{{ formatBytes(item.size_bytes) }}</span>
        </div>
        <p class="faint tiny">
          {{ messages.virtualMachines.planTotal(formatBytes(virtualMachinePlan.total_bytes, { approximate: virtualMachinePlan.total_bytes_unknown > 0 })) }}
        </p>
        <div v-for="blocker in virtualMachinePlan.blockers" :key="blocker" class="banner banner--danger">
          <span>✕</span><span>{{ blocker }}</span>
        </div>
        <label class="confirm" style="padding-top: 8px">
          <input
            v-model="virtualMachineAcknowledged"
            class="check check--confirm"
            type="checkbox"
            :disabled="executing"
          />
          <span class="confirm__body">
            <span class="confirm__eyebrow">
              {{ virtualMachineAcknowledged ? messages.plan.confirmed : messages.plan.confirmRequired }}
            </span>
            <span class="confirm__text">{{ messages.virtualMachines.ackConfirm }}</span>
            <span v-if="!virtualMachineAcknowledged" class="confirm__hint">{{ messages.plan.confirmHint }}</span>
          </span>
        </label>
        <div class="actionbar__side" style="justify-content: flex-end; padding-top: 8px">
          <button class="btn btn--danger" :disabled="!canRun" @click="executeVirtualMachineCleanup">
            {{ executing ? messages.virtualMachines.running : messages.virtualMachines.execute }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="virtualMachineLastResult.length > 0" class="card">
      <div class="card__head">
        <h2>{{ messages.virtualMachines.resultTitle }}</h2>
        <button class="btn" @click="openSystemTrash">{{ messages.virtualMachines.openTrash }}</button>
      </div>
      <div class="card__body">
        <p class="muted">
          {{ messages.virtualMachines.resultSummary(virtualMachineResultSummary.trashed, formatBytes(virtualMachineResultSummary.bytes, { approximate: virtualMachineResultSummary.unknown > 0 }), virtualMachineResultSummary.failed) }}
        </p>
        <table class="table">
          <thead>
            <tr>
              <th class="cell-target">{{ messages.virtualMachines.columns.target }}</th>
              <th class="cell-detail">{{ messages.virtualMachines.columns.detail }}</th>
              <th class="cell-outcome">{{ messages.virtualMachines.columns.result }}</th>
              <th class="cell-size cell-bytes">{{ messages.virtualMachines.columns.size }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(item, index) in virtualMachineLastResult" :key="`${item.target}-${index}`">
              <td class="cell-target"><div class="row-wrap"><span class="mono">{{ item.target }}</span></div></td>
              <td class="cell-detail tiny faint">{{ detailText(item.detail_code, item.detail_args, item.detail) }}</td>
              <td class="cell-outcome"><span class="outcome" :class="`outcome--${item.result}`">{{ messages.common.outcome[item.result] }}</span></td>
              <td class="cell-size cell-bytes numeric">{{ formatBytes(item.size_bytes) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div class="actionbar">
      <span class="actionbar__summary faint tiny">{{ messages.virtualMachines.footer }}</span>
      <div class="actionbar__side" style="margin-left: auto">
        <button class="btn" @click="goTo('welcome')">{{ messages.virtualMachines.backToProject }}</button>
      </div>
    </div>
  </div>
</template>
