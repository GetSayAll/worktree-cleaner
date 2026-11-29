<script setup lang="ts">
import { computed, onMounted } from "vue";
import {
  executeErrorMessage,
  executeToolDataCleanup,
  executing,
  goTo,
  logError,
  selectedToolData,
  startToolDataScan,
  toolDataError,
  toolDataLastResult,
  toolDataPlan,
  toolDataResultSummary,
  toolDataRoot,
  toolDataSample,
  toolDataScanning,
  toolDataSnapshot,
  toggleGroupToolData,
  toggleToolData
} from "../state";
import SafetyBadge from "../components/SafetyBadge.vue";
import ReasonList from "../components/ReasonList.vue";
import RevealPathButton from "../components/RevealPathButton.vue";
import StatCard from "../components/StatCard.vue";
import {
  compareSizeNullsLast,
  detailText,
  formatBytes,
  formatCount,
  formatRelTime,
  warningText
} from "../format";
import { messages } from "../i18n";
import { isDesktop, openTrash, pickDirectory } from "../platform";

const desktop = isDesktop();
const records = computed(() => toolDataSnapshot.value?.records ?? []);
const visibleRecords = computed(() =>
  [...records.value].sort(
    (a, b) => compareSizeNullsLast(a.size_bytes, b.size_bytes) || a.name.localeCompare(b.name)
  )
);
const selectableSafes = computed(() =>
  records.value
    .filter((record) => record.kind === "cache" && record.cache_tag && record.safety.status === "Safe")
    .map((record) => record.path)
);
const allSafeSelected = computed(
  () =>
    selectableSafes.value.length > 0 &&
    selectableSafes.value.every((path) => selectedToolData.value.includes(path))
);
const selected = computed(() =>
  records.value.filter((record) => selectedToolData.value.includes(record.path))
);
const totalBytes = computed(() =>
  visibleRecords.value.reduce((sum, record) => sum + (record.size_bytes ?? 0), 0)
);
const totalUnknown = computed(
  () => visibleRecords.value.filter((record) => record.size_bytes === null).length
);
const excluded = computed(() => toolDataSnapshot.value?.excluded ?? 0);
const hasPlan = computed(
  () => toolDataPlan.value.deletions.length > 0 || toolDataPlan.value.blockers.length > 0
);
const canRun = computed(
  () =>
    desktop &&
    !toolDataScanning.value &&
    !executing.value &&
    toolDataPlan.value.deletions.length > 0 &&
    toolDataPlan.value.blockers.length === 0
);

onMounted(() => {
  // The browser preview shows the sample. A desktop page waits for the reader to
  // choose a directory; scanning the home directory without asking would be a
  // surprising, slow walk.
  if (!desktop && !toolDataSnapshot.value) {
    void startToolDataScan("");
  }
});

async function chooseFolder() {
  try {
    const picked = await pickDirectory(messages.toolData.scopeTitle);
    if (picked !== null) {
      toolDataRoot.value = picked;
      void startToolDataScan(picked);
    }
  } catch {
    // The page's scan failure notice covers the next state.
  }
}

function scan() {
  void startToolDataScan(toolDataRoot.value);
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
        <h1>{{ messages.toolData.title }}</h1>
        <p class="faint tiny">{{ messages.toolData.lede }}</p>
      </div>
      <div class="row-wrap">
        <span v-if="toolDataSample" class="badge badge--accent">{{ messages.app.sampleData }}</span>
        <button class="btn" :disabled="toolDataScanning || executing" @click="scan">
          {{ toolDataScanning ? messages.toolData.scanning : messages.toolData.rescan }}
        </button>
      </div>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.toolData.scopeTitle }}</h2>
        <span class="faint tiny">{{ messages.toolData.scopeHint }}</span>
      </div>
      <div class="card__body">
        <div class="row-wrap">
          <input
            v-model="toolDataRoot"
            class="input input--mono"
            :placeholder="messages.toolData.pathPlaceholder"
            @keyup.enter="scan"
          />
          <button class="btn" :disabled="toolDataScanning || executing" @click="chooseFolder">
            {{ messages.toolData.chooseFolder }}
          </button>
          <button class="btn btn--primary" :disabled="!toolDataRoot.trim() || toolDataScanning || executing" @click="scan">
            {{ messages.toolData.scan }}
          </button>
        </div>
        <p v-if="!toolDataRoot.trim()" class="field__hint">{{ messages.toolData.noScope }}</p>
      </div>
    </div>

    <p class="rules-summary"><strong>{{ messages.rules.shortLabel }}</strong>{{ messages.toolData.rulesSummary }}</p>

    <div v-if="!desktop" class="notice">{{ messages.preview.notice }}</div>
    <div v-if="toolDataError" class="notice notice--unsafe">{{ messages.toolData.scanFailed }}</div>
    <div v-if="executeErrorMessage" class="notice notice--unsafe">{{ executeErrorMessage }}</div>
    <p v-if="logError" class="notice notice--unsafe">{{ messages.errors.logWrite(logError) }}</p>

    <div class="stat-grid">
      <StatCard
        :label="messages.toolData.stats.directories"
        :value="String(visibleRecords.length)"
        :sub="messages.toolData.stats.directoriesSub"
      />
      <StatCard
        :label="messages.toolData.stats.bytes"
        tone="accent"
        :value="formatBytes(totalBytes, { approximate: totalUnknown > 0 })"
        :sub="totalUnknown > 0 ? messages.toolData.stats.bytesUnknown(totalUnknown) : messages.toolData.stats.bytesSub"
      />
      <StatCard
        :label="messages.toolData.stats.excluded"
        :value="String(excluded)"
        :sub="messages.toolData.stats.excludedSub(excluded)"
      />
    </div>

    <div v-for="warning in toolDataSnapshot?.warnings || []" :key="warning" class="banner banner--warn">
      <span>⚠</span>
      <span>{{ warningText(warning) }}</span>
    </div>

    <div v-if="excluded > 0" class="notice">
      <span>·</span>
      <span>{{ messages.toolData.excludedNotice(excluded) }}</span>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.toolData.inventoryTitle }}</h2>
        <span class="faint tiny">{{ messages.toolData.inventoryHint }}</span>
      </div>
      <div class="card__body card__body--flush">
        <div class="select-all">
          <input
            class="check"
            type="checkbox"
            :checked="allSafeSelected"
            :disabled="selectableSafes.length === 0 || executing"
            @change="toggleGroupToolData(selectableSafes, !allSafeSelected)"
          />
          <span>{{ messages.toolData.selectAll }}</span>
        </div>

        <div v-for="record in visibleRecords" :key="record.path" class="item-row">
          <div class="item-row__check">
            <input
              class="check"
              type="checkbox"
              :checked="selectedToolData.includes(record.path)"
              :disabled="record.kind !== 'cache' || !record.cache_tag || record.safety.status !== 'Safe' || executing"
              :title="record.safety.status === 'Unsafe' ? messages.common.unsafeTooltip : ''"
              @change="toggleToolData(record.path)"
            />
          </div>
          <div class="item-row__main">
            <div class="item-row__head">
              <span class="chip">{{ record.kind === "cache" ? messages.toolData.cacheTag : messages.toolData.unknown }}</span>
              <span class="item-row__name" :title="record.path">{{ record.name }}</span>
            </div>
            <div class="item-row__meta">
              <span>{{ messages.toolData.files(formatCount(record.file_count)) }}</span>
              <span>·</span>
              <span>{{ formatRelTime(record.last_updated_at) }}</span>
            </div>
            <div class="item-row__foot">
              <div class="item-row__reasons">
                <ReasonList :reasons="record.safety.reasons" />
              </div>
              <RevealPathButton :path="record.path" />
            </div>
          </div>
          <div class="item-row__figures">
            <span class="item-row__size">{{ formatBytes(record.size_bytes) }}</span>
            <SafetyBadge :status="record.safety.status" />
          </div>
        </div>
        <div v-if="visibleRecords.length === 0" class="empty">
          {{ messages.toolData.empty }}
        </div>
      </div>
    </div>

    <div v-if="hasPlan" class="card">
      <div class="card__head">
        <h2>{{ messages.toolData.planTitle }}</h2>
        <span class="faint tiny">{{ messages.toolData.planHint }}</span>
      </div>
      <div class="card__body">
        <p class="faint tiny">{{ messages.toolData.planLede }}</p>
        <p v-if="selected.length === 0" class="faint">{{ messages.toolData.noSelection }}</p>
        <div v-for="item in toolDataPlan.deletions" :key="item.path" class="row-wrap" style="padding: 6px 0">
          <span class="chip">{{ messages.toolData.cacheTag }}</span>
          <span class="mono">{{ item.name }}</span>
          <span class="numeric faint">{{ formatBytes(item.size_bytes) }}</span>
        </div>
        <p class="faint tiny">
          {{ messages.toolData.planTotal(formatBytes(toolDataPlan.total_bytes, { approximate: toolDataPlan.total_bytes_unknown > 0 })) }}
        </p>
        <div v-for="blocker in toolDataPlan.blockers" :key="blocker" class="banner banner--danger">
          <span>✕</span><span>{{ blocker }}</span>
        </div>
        <div class="actionbar__side" style="justify-content: flex-end; padding-top: 8px">
          <button class="btn btn--danger" :disabled="!canRun" @click="executeToolDataCleanup">
            {{ executing ? messages.toolData.running : messages.toolData.execute }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="toolDataLastResult.length > 0" class="card">
      <div class="card__head">
        <h2>{{ messages.toolData.resultTitle }}</h2>
        <button class="btn" @click="openSystemTrash">{{ messages.toolData.openTrash }}</button>
      </div>
      <div class="card__body">
        <p class="muted">
          {{ messages.toolData.resultSummary(toolDataResultSummary.trashed, formatBytes(toolDataResultSummary.bytes, { approximate: toolDataResultSummary.unknown > 0 }), toolDataResultSummary.failed) }}
        </p>
        <table class="table">
          <thead>
            <tr>
              <th class="cell-target">{{ messages.toolData.columns.target }}</th>
              <th class="cell-detail">{{ messages.toolData.columns.detail }}</th>
              <th class="cell-outcome">{{ messages.toolData.columns.result }}</th>
              <th class="cell-size cell-bytes">{{ messages.toolData.columns.size }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(item, index) in toolDataLastResult" :key="`${item.target}-${index}`">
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
      <span class="actionbar__summary faint tiny">{{ messages.toolData.footer }}</span>
      <div class="actionbar__side" style="margin-left: auto">
        <button class="btn" @click="goTo('welcome')">{{ messages.toolData.backToProject }}</button>
      </div>
    </div>
  </div>
</template>
